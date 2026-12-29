//! The sounds of the words, from the International Phonetic Alphabet (IPA) to the symbols of Kokoro.

/// The number of each symbol of the model: `vocab` of `config.json` of Kokoro-82M.
const SYMBOLS: &[(char, i32)] = &[
    (';', 1),
    (':', 2),
    (',', 3),
    ('.', 4),
    ('!', 5),
    ('?', 6),
    ('—', 9),
    ('…', 10),
    ('"', 11),
    ('(', 12),
    (')', 13),
    ('“', 14),
    ('”', 15),
    (' ', 16),
    ('\u{303}', 17),
    ('ʣ', 18),
    ('ʥ', 19),
    ('ʦ', 20),
    ('ʨ', 21),
    ('ᵝ', 22),
    ('ꭧ', 23),
    ('A', 24),
    ('I', 25),
    ('O', 31),
    ('Q', 33),
    ('S', 35),
    ('T', 36),
    ('W', 39),
    ('Y', 41),
    ('ᵊ', 42),
    ('a', 43),
    ('b', 44),
    ('c', 45),
    ('d', 46),
    ('e', 47),
    ('f', 48),
    ('h', 50),
    ('i', 51),
    ('j', 52),
    ('k', 53),
    ('l', 54),
    ('m', 55),
    ('n', 56),
    ('o', 57),
    ('p', 58),
    ('q', 59),
    ('r', 60),
    ('s', 61),
    ('t', 62),
    ('u', 63),
    ('v', 64),
    ('w', 65),
    ('x', 66),
    ('y', 67),
    ('z', 68),
    ('ɑ', 69),
    ('ɐ', 70),
    ('ɒ', 71),
    ('æ', 72),
    ('β', 75),
    ('ɔ', 76),
    ('ɕ', 77),
    ('ç', 78),
    ('ɖ', 80),
    ('ð', 81),
    ('ʤ', 82),
    ('ə', 83),
    ('ɚ', 85),
    ('ɛ', 86),
    ('ɜ', 87),
    ('ɟ', 90),
    ('ɡ', 92),
    ('ɥ', 99),
    ('ɨ', 101),
    ('ɪ', 102),
    ('ʝ', 103),
    ('ɯ', 110),
    ('ɰ', 111),
    ('ŋ', 112),
    ('ɳ', 113),
    ('ɲ', 114),
    ('ɴ', 115),
    ('ø', 116),
    ('ɸ', 118),
    ('θ', 119),
    ('œ', 120),
    ('ɹ', 123),
    ('ɾ', 125),
    ('ɻ', 126),
    ('ʁ', 128),
    ('ɽ', 129),
    ('ʂ', 130),
    ('ʃ', 131),
    ('ʈ', 132),
    ('ʧ', 133),
    ('ʊ', 135),
    ('ʋ', 136),
    ('ʌ', 138),
    ('ɣ', 139),
    ('ɤ', 140),
    ('χ', 142),
    ('ʎ', 143),
    ('ʒ', 147),
    ('ʔ', 148),
    ('ˈ', 156),
    ('ˌ', 157),
    ('ː', 158),
    ('ʰ', 162),
    ('ʲ', 164),
    ('↓', 169),
    ('→', 171),
    ('↗', 172),
    ('↘', 173),
    ('ᵻ', 177),
];

/// The IPA that the model writes in another way: one letter for each diphthong, and the letters of its British voices
/// for "air" and "ash".
const WRITTEN: &[(&str, &str)] = &[
    ("eɪ", "A"),
    ("aɪ", "I"),
    ("oʊ", "O"),
    ("əʊ", "Q"),
    ("aʊ", "W"),
    ("ɔɪ", "Y"),
    ("ɛə", "ɛː"),
    ("æ", "a"),
    // Between the two parts of "well-known": the model reads them as one word.
    ("-", ""),
];

/// The vowels of the IPA that the model has.
const VOWELS: &str = "aeiouyæøœɐɑɒɔəɚɛɜɤɨɪɯʊʌᵊᵻ";

/// The stress marks.
const STRESS: [char; 2] = ['ˈ', 'ˌ'];

/// The numbers of the symbols of the model for `ipa`. The error is the first symbol that the model does not have.
pub fn symbols(ipa: &str) -> Result<Vec<i32>, char> {
    let mut written = String::with_capacity(ipa.len());
    let mut rest = ipa;
    while let Some(first) = rest.chars().next() {
        if let Some((from, to)) = WRITTEN.iter().find(|(from, _)| rest.starts_with(from)) {
            written.push_str(to);
            rest = &rest[from.len()..];
        } else if first.is_ascii_uppercase() {
            // A capital is a diphthong of the model, and never IPA.
            return Err(first);
        } else {
            written.push(first);
            rest = &rest[first.len_utf8()..];
        }
    }
    let number = |symbol: char| SYMBOLS.iter().find(|(known, _)| *known == symbol);
    written.chars().map(|symbol| number(symbol).map(|(_, id)| *id).ok_or(symbol)).collect()
}

/// The `sounds` that a person gives for a word, in the form of `aula-voice-g2p`: one letter for "j" and for "ch", and
/// the stress mark before the vowel, not before the syllable.
pub fn given(sounds: &str) -> Result<String, String> {
    let bad = |why: String| format!("the sounds \"{sounds}\" are not correct: {why}");
    let letters = sounds.replace("d͡ʒ", "ʤ").replace("t͡ʃ", "ʧ").replace("dʒ", "ʤ");
    // The full stop between two syllables has no sound.
    let letters = letters.replace("tʃ", "ʧ").replace('.', "").replace('r', "ɹ").replace('g', "ɡ");
    let mut out = String::with_capacity(letters.len());
    let mut stress = None;
    let mut letters = letters.chars().peekable();
    while let Some(letter) = letters.next() {
        let sound = letter.is_alphabetic() || letter == '\u{303}' || letter == 'ː';
        if STRESS.contains(&letter) {
            if stress.replace(letter).is_some() {
                return Err(bad("two stress marks have no vowel between them".into()));
            }
            continue;
        }
        if letter != ' ' && (!sound || symbols(letter.encode_utf8(&mut [0; 4])).is_err()) {
            return Err(bad(format!("the model has no sound for \"{letter}\"")));
        }
        if VOWELS.contains(letter) {
            out.extend(stress.take());
        }
        // The vowel of "bed", which many dictionaries write with "e".
        out.push(if letter == 'e' && letters.peek() != Some(&'ɪ') { 'ɛ' } else { letter });
    }
    if stress.is_some() {
        return Err(bad("a stress mark has no vowel after it".into()));
    }
    if !out.contains(char::is_alphabetic) {
        return Err(bad("they are empty".into()));
    }
    Ok(out)
}
