//! The speech of a sentence: Kokoro, with its British voices.

use std::collections::HashMap;
use std::fs;
use std::sync::Arc;

use aula_voice_g2p::ipa;
use aula_voice_g2p::neural::{NeuralG2p, has_words};
use aula_voice_g2p::spoken::{Language, has_inline_form, marks, say_text};
use rten::{Model, NodeId, RunOptions, ThreadPool};
use rten_tensor::NdTensor;
use rten_tensor::prelude::*;
use serde::Deserialize;

use crate::Failure;
use crate::files::Folder;
use crate::sounds;
use crate::voices::{MODEL, TEXT_MODEL, VOICES};

/// The most bytes of a sentence.
const SENTENCE_BYTES: usize = 2000;
/// The most symbols of the sounds of a sentence: the model has 512 places, and the first and the last are empty.
const SYMBOLS: usize = 510;
/// The numbers of the style of a voice. A voice has one style for each count of symbols.
const STYLE: usize = 256;
/// The samples of a second.
const RATE: u32 = 24_000;

/// The spectrum of the pitch in the model: the loudness of each frequency, and then its phase.
const PITCH: &str = "/decoder/decoder/generator/Concat_3_output_0";
/// The other value that the last part of the model reads.
const FRAMES: &str = "/decoder/decoder/decode.3/Div_4_output_0";

/// Kokoro with its voices, and the model that reads the text, loaded.
pub struct Speech {
    model: Model,
    /// The inputs `input_ids`, `style` and `speed`.
    inputs: [NodeId; 3],
    /// The values between the two parts of the model: [`PITCH`] and [`FRAMES`].
    middle: [NodeId; 2],
    output: NodeId,
    /// The file of the text model. Each sentence starts from it: the loaded model keeps each sentence that it reads.
    text_model: Vec<u8>,
    /// The styles of each voice by its id.
    voices: HashMap<&'static str, Vec<f32>>,
}

/// The sounds of one word of a sentence.
#[derive(Deserialize)]
pub struct Given {
    /// The place of the word in the text, from 1.
    word: usize,
    /// Its sounds, in the International Phonetic Alphabet.
    sounds: String,
}

/// Why a sentence has no speech.
pub enum Refused {
    /// The server does not have the voice.
    Voice(String),
    /// The model cannot speak the sentence.
    Sentence(String),
    Server(String),
}

impl From<rten::RunError> for Refused {
    fn from(error: rten::RunError) -> Self {
        Self::Server(error.to_string())
    }
}

impl From<rten::TryFromValueError> for Refused {
    fn from(error: rten::TryFromValueError) -> Self {
        Self::Server(error.to_string())
    }
}

impl Speech {
    /// Loads the models and all the voices from `folder`.
    pub async fn load(folder: &Folder) -> Result<Self, Failure> {
        let model = Model::load_file(folder.file(&MODEL).await?)?;
        let inputs =
            [model.node_id("input_ids")?, model.node_id("style")?, model.node_id("speed")?];
        let middle = [model.node_id(PITCH)?, model.node_id(FRAMES)?];
        let output = model.node_id("waveform")?;
        let text_model = fs::read(folder.file(&TEXT_MODEL).await?)?;
        NeuralG2p::new(Language::English, &text_model)?;
        let mut voices = HashMap::new();
        for voice in &VOICES {
            let bytes = fs::read(folder.file(&voice.file).await?)?;
            let (numbers, _) = bytes.as_chunks::<4>();
            voices.insert(voice.id, numbers.iter().map(|b| f32::from_le_bytes(*b)).collect());
        }
        Ok(Self { model, inputs, middle, output, text_model, voices })
    }

    /// The WAV file of `text` with the voice `voice`: 16-bit PCM, mono, 24 kHz. The words of `given` get their sounds.
    pub fn say(&self, voice: &str, text: &str, given: &[Given]) -> Result<Vec<u8>, Refused> {
        let known = self.voices.get(voice);
        let styles = known.ok_or_else(|| {
            Refused::Voice(format!("no voice \"{voice}\": GET /voices has the list"))
        })?;
        if text.len() > SENTENCE_BYTES {
            return Err(Refused::Sentence(format!(
                "the sentence has {} bytes, and the limit is {SENTENCE_BYTES}",
                text.len()
            )));
        }
        let read = self.read(&with_sounds(text, given).map_err(Refused::Sentence)?)?;
        let symbols = sounds::numbers(&read).map_err(|symbol| {
            Refused::Server(format!("the model has no symbol \"{symbol}\" for the sounds {read}"))
        })?;
        let samples = self.samples(styles, &symbols)?;
        Ok(wav(&samples))
    }

    /// The sounds of `text`, in the symbols of the G2P.
    fn read(&self, text: &str) -> Result<String, Refused> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let said = say_text(text, &words, Language::English, str::to_owned, str::to_owned);
        if !has_words(&said) {
            return Err(Refused::Sentence("the text has no words".to_owned()));
        }
        let mut reader =
            NeuralG2p::new(Language::English, &self.text_model).map_err(Refused::Server)?;
        let reading = reader.read(&said).map_err(Refused::Sentence)?;
        if !has_words(&reading.phonemes) {
            return Err(Refused::Sentence("the server cannot read the words of the text".into()));
        }
        Ok(reading.phonemes)
    }

    /// The samples of the sounds `symbols`.
    fn samples(&self, styles: &[f32], symbols: &[i32]) -> Result<Vec<f32>, Refused> {
        let count = symbols.len();
        let style = (count - 1) * STYLE;
        let Some(style) = styles.get(style..style + STYLE).filter(|_| count <= SYMBOLS) else {
            return Err(Refused::Sentence(format!(
                "the sentence has {count} sounds, and the limit is {SYMBOLS}"
            )));
        };
        let ids: Vec<i32> = [&[0], symbols, &[0]].concat();
        let ids = NdTensor::from_data([1, ids.len()], ids);
        let style = NdTensor::from_data([1, STYLE], style.to_vec());
        let speed = NdTensor::from_data([1], vec![1.0_f32]);
        // One thread for each sentence: the sentences of the other requests use the other cores, and the number of the
        // threads changes the last digits of the samples.
        let threads = Arc::new(ThreadPool::with_num_threads(1));
        let options = || Some(RunOptions::default().with_thread_pool(Some(Arc::clone(&threads))));

        let [ids_input, style_input, speed_input] = self.inputs;
        let [pitch_node, frames_node] = self.middle;
        let first = vec![
            (ids_input, ids.view().into()),
            (style_input, style.view().into()),
            (speed_input, speed.view().into()),
        ];
        let [pitch, frames] = self.model.run_n(first, self.middle, options())?;
        let mut pitch: NdTensor<f32, 3> = pitch.try_into()?;
        correct_phases(&mut pitch);
        let last = vec![
            (pitch_node, pitch.into()),
            (frames_node, frames.into()),
            (style_input, style.view().into()),
        ];
        let [sound] = self.model.run_n(last, [self.output], options())?;
        let sound: NdTensor<f32, 2> = sound.try_into()?;
        let samples = sound.to_vec();
        if samples.iter().any(|x| x.is_nan()) {
            return Err(Refused::Server("the model gave a sample that is not a number".to_owned()));
        }
        Ok(samples)
    }
}

/// Gives each phase of [`PITCH`] the value of the original model, which has atan2(y, x). The ONNX file has atan(y / x), and
/// then adds or subtracts π. Two values are different:
///
/// - In a silence, x and y are 0, and 0 / 0 is not a number: then the whole sentence is silent. The phase is 0 there.
/// - The first and the last frequency always have y = 0. When x is negative, the ONNX file gives -π, and the original model
///   π. With -π, the speech has a loud noise above 4 kHz.
fn correct_phases(pitch: &mut NdTensor<f32, 3>) {
    pitch.apply(|x| if x.is_nan() { 0.0 } else { *x });
    // One loudness for each frequency, and then one phase for each.
    let frequencies = pitch.size(1) / 2;
    for row in [frequencies, 2 * frequencies - 1] {
        pitch.slice_mut((.., row)).apply(|phase| phase.abs());
    }
}

/// `text`, with the sounds of `given` in the inline form of `aula-voice-g2p`: `[word](/sounds/)`.
fn with_sounds(text: &str, given: &[Given]) -> Result<String, String> {
    // A square bracket of the text is never the start of an inline form.
    let text = text.replace('[', "(").replace(']', ")");
    let mut words: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
    let count = words.len();
    for Given { word: place, sounds } in given {
        let Some(word) = place.checked_sub(1).and_then(|place| words.get_mut(place)) else {
            return Err(format!("`ipa` has the word {place}, and the text has {count} words"));
        };
        if has_inline_form(word) {
            return Err(format!("`ipa` has the word {place} two times"));
        }
        let (before, inside, after) = marks(word);
        let symbols = ipa::symbols(Language::English, sounds).map_err(|why| {
            format!("the sounds \"{sounds}\" of the word {place} are not correct: {why}")
        })?;
        *word = format!("{before}[{inside}](/{symbols}/){after}");
    }
    Ok(words.join(" "))
}

/// The WAV file of `samples`: 16-bit PCM, one channel.
fn wav(samples: &[f32]) -> Vec<u8> {
    let size = 2 * samples.len() as u32;
    let mut file = Vec::with_capacity(44 + 2 * samples.len());
    file.extend(b"RIFF");
    file.extend((36 + size).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    // PCM, one channel.
    file.extend([1, 0, 1, 0]);
    file.extend(RATE.to_le_bytes());
    file.extend((2 * RATE).to_le_bytes());
    // The bytes of a sample, and its bits.
    file.extend([2, 0, 16, 0]);
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    let loudest = f32::from(i16::MAX);
    file.extend(samples.iter().flat_map(|x| ((x * loudest).round() as i16).to_le_bytes()));
    file
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::*;

    #[test]
    fn the_phases_are_those_of_atan2() {
        // The loudness and the phase of three frequencies, in two moments.
        let given = vec![1.0, 0.0, 1.0, 0.0, 1.0, 0.0, -PI, f32::NAN, -2.0, f32::NAN, -PI, 0.0];
        let mut pitch = NdTensor::from_data([1, 6, 2], given);
        correct_phases(&mut pitch);
        assert_eq!(pitch.to_vec(), [1.0, 0.0, 1.0, 0.0, 1.0, 0.0, PI, 0.0, -2.0, 0.0, PI, 0.0]);
    }
}
