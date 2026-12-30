//! The British voices of Kokoro (Kokoro-82M v1.0, Apache-2.0): the facts that `GET /voices` gives, and the files of
//! the models and of each voice.

use serde::Serialize;

/// The version of the sound of all the voices. A client keeps the speech of a sentence until this text changes.
///
/// Change it when the same text gets another sound: with other weights, another file of a voice, another version of
/// the runtime (`rten`) or of `aula-voice-g2p`, another symbol in `sounds.rs`, or another
/// calculation in `speech.rs`. Do not change it for another reason:
/// each client then makes all its speech again.
const VERSION: &str = "2";

/// The ONNX export of Kokoro, at one commit.
macro_rules! kokoro {
    ($path:literal) => {
        concat!(
            "https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX/resolve/",
            "1939ad2a8e416c0acfeecc08a694d14ef25f2231/",
            $path
        )
    };
}

/// A file on its host.
pub struct File {
    pub name: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
}

/// The weights of Kokoro, as 32-bit numbers. With the 16-bit file, the sound is further from that of the original model.
pub const MODEL: File = File {
    name: "model.onnx",
    url: kokoro!("onnx/model.onnx"),
    sha256: "8fbea51ea711f2af382e88c833d9e288c6dc82ce5e98421ea61c058ce21a34cb",
};

/// The model that reads English text (CC BY-SA 4.0), from the host of aula.
pub const TEXT_MODEL: File = File {
    name: "g2p_en-9738dbbf.safetensors",
    url: "https://aula.lucasavila.com/aula-cdn/aula-models/g2p/g2p_en-9738dbbf.safetensors",
    sha256: "9738dbbf5da911f95a27006ac19117456fcd00f8173d20240b958bd8df6a0aeb",
};

/// A voice, as `GET /voices` gives it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Voice {
    pub id: &'static str,
    name: &'static str,
    gender: Gender,
    locale: &'static str,
    description: &'static str,
    /// The price of one minute of sound, in US dollars.
    dollars_per_minute: u32,
    version: &'static str,
    #[serde(skip)]
    pub file: File,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum Gender {
    Female,
    Male,
}

/// The voices. An id never changes, and never gets another speaker. The eighth British voice of Kokoro, George, is not
/// here: aula has a narrator with that name.
pub static VOICES: [Voice; 7] = [
    Voice {
        id: "kokoro/emma",
        name: "Emma",
        gender: Gender::Female,
        locale: "en-GB",
        description: "A woman with a voice of medium pitch. The authors of Kokoro give it their best grade of these voices (B-): use it first.",
        dollars_per_minute: 0,
        version: VERSION,
        file: File {
            name: "bf_emma.bin",
            url: kokoro!("voices/bf_emma.bin"),
            sha256: "669fe0647f9dd04fcab92f1439a40eeb4c8b4ab1f82e4996fe3d918ce4a63b73",
        },
    },
    Voice {
        id: "kokoro/isabella",
        name: "Isabella",
        gender: Gender::Female,
        locale: "en-GB",
        description: "A woman with a voice of medium to high pitch, the loudest of these voices. The grade of its authors is C.",
        dollars_per_minute: 0,
        version: VERSION,
        file: File {
            name: "bf_isabella.bin",
            url: kokoro!("voices/bf_isabella.bin"),
            sha256: "3754352c4aaa46d17f27654ab7518d65b62ad6163a0f55a5f4330c2da2c4e94f",
        },
    },
    Voice {
        id: "kokoro/alice",
        name: "Alice",
        gender: Gender::Female,
        locale: "en-GB",
        description: "A woman with a high voice. The grade of its authors is D.",
        dollars_per_minute: 0,
        version: VERSION,
        file: File {
            name: "bf_alice.bin",
            url: kokoro!("voices/bf_alice.bin"),
            sha256: "08afa6ba24da61ea5e8efa139e5aadc938d83f0a6da5a900adaf763ac1da5573",
        },
    },
    Voice {
        id: "kokoro/lily",
        name: "Lily",
        gender: Gender::Female,
        locale: "en-GB",
        description: "A woman with a voice of medium pitch, a little slower than Emma. The grade of its authors is D.",
        dollars_per_minute: 0,
        version: VERSION,
        file: File {
            name: "bf_lily.bin",
            url: kokoro!("voices/bf_lily.bin"),
            sha256: "5e0ee32ebe64a467124976b14e69590746f1c4ce41a12b587a50c862edfea335",
        },
    },
    Voice {
        id: "kokoro/fable",
        name: "Fable",
        gender: Gender::Male,
        locale: "en-GB",
        description: "A man with a voice of medium pitch. The authors of Kokoro give it their best grade of these men (C).",
        dollars_per_minute: 0,
        version: VERSION,
        file: File {
            name: "bm_fable.bin",
            url: kokoro!("voices/bm_fable.bin"),
            sha256: "f889083196807b4adb15e9204252165f503b8d33d3982e681c52443c49d798f1",
        },
    },
    Voice {
        id: "kokoro/lewis",
        name: "Lewis",
        gender: Gender::Male,
        locale: "en-GB",
        description: "A man with a low, slow voice. The grade of its authors is D+.",
        dollars_per_minute: 0,
        version: VERSION,
        file: File {
            name: "bm_lewis.bin",
            url: kokoro!("voices/bm_lewis.bin"),
            sha256: "b8f671cef828c30e66fdf0b0756a76bba58f6bb3398cbbf27058642acbcedb97",
        },
    },
    Voice {
        id: "kokoro/daniel",
        name: "Daniel",
        gender: Gender::Male,
        locale: "en-GB",
        description: "A man with a voice of medium pitch. The grade of its authors is D.",
        dollars_per_minute: 0,
        version: VERSION,
        file: File {
            name: "bm_daniel.bin",
            url: kokoro!("voices/bm_daniel.bin"),
            sha256: "6b3194bbceffb746733cbc22c8f593dd44e401a71d53895a2dca891bc595a1e8",
        },
    },
];
