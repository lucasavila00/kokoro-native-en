# kokoro-native-en

A speech server: the British voices of [Kokoro](https://huggingface.co/hexgrad/Kokoro-82M) on a Linux x86-64 CPU. It gets a sentence and a voice, and gives the audio. It is free, and needs no GPU and no account.

It is an example of a speech server for [aula](https://github.com/lucasavila00/aula), a program that makes narrated videos. aula speaks its own voices, and gets each other voice from a server with this small HTTP API. Other programs can use the server too.

**The server has no authentication: run it in a private network.** Each program that can reach it can use it. The command below lets only the programs of the same computer reach it. For a program in another container, put both in one Docker network and leave out `--publish`.

## Run it

```bash
docker run --detach --name kokoro-native-en --restart unless-stopped \
  --publish 127.0.0.1:8080:8080 --volume kokoro-voices:/voices \
  ghcr.io/lucasavila00/kokoro-native-en
```

When it starts, the server downloads the files that the volume `/voices` does not have, and checks the SHA-256 of each file. Then it loads the models one time. It is ready when `docker logs kokoro-native-en` shows `listening on http://0.0.0.0:8080`.

For an install that does not change, use the tag of one commit: `ghcr.io/lucasavila00/kokoro-native-en:<commit>`, with the full SHA of a commit of `main`.

The server runs as the user 1000. A Docker volume has the correct owner. If you use a folder of the computer in its place, give the folder to the user 1000.

### The downloads

The image is 27 MB. The first start downloads 332 MB to the volume:

| Files | Size | From |
| --- | --- | --- |
| The model of the speech, with 32-bit weights | 325 MB | [onnx-community/Kokoro-82M-v1.0-ONNX](https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX) on Hugging Face |
| The 7 voices | 3.7 MB | The same |
| The model that reads the text | 3.2 MB | `aula.lucasavila.com` |

### Another address or folder

The image has the arguments `0.0.0.0:8080 /voices`. To change them, put both after the name of the image.

| Argument | Meaning |
| --- | --- |
| `<address>` | The IP address and the port. With the port 0, the system selects one. |
| `<folder>` | The folder of the files. A file is at `<sha256>/<name>`. |

## The CPU and the memory

- The CPU must be x86-64. Use one with AVX2: the server has slow code for a CPU without it, and nobody tested that code.
- One sentence uses one thread. The server speaks one sentence for each thread of the CPU at the same time, or fewer when the container has a CPU limit. The other requests wait, first in, first out.
- A sentence of 13 words, with 4 seconds of sound, takes about 3 seconds on an AMD Ryzen 7 5700.
- The server uses 425 MB of memory, and about 180 MB more for each sentence of that length at the same time: 16 sentences took 3.1 GB. A longer sentence uses more. Give the container a CPU limit when it has less memory.

## The API

Two calls: the list of the voices, and the speech of one sentence.

```bash
curl http://localhost:8080/voices

curl http://localhost:8080/speech -o speech.wav \
  --json '{ "voice": "kokoro/emma", "text": "The derivative is the slope of the curve." }'
```

`GET /health` answers `200` and `ok`: the voices are loaded.

### `GET /voices`

The answer is JSON:

```ts
interface Voices { voices: Voice[] }
interface Voice {
  id: string;          // "kokoro/emma"
  name: string;        // "Emma"
  gender: "female" | "male";
  locale: string;      // "en-GB"
  description: string; // one line
  dollarsPerMinute: 0; // the price of one minute of sound, in US dollars: the server is free
  version: string;     // another text = the same sentence has another sound
}
```

A program can keep the audio of a sentence. It must ask for the sentence again only when the `version` of the voice changes.

The voices are `alice`, `emma`, `isabella` and `lily` (female), and `daniel`, `fable` and `lewis` (male).

### `POST /speech`

The body is JSON, with the content type `application/json`:

| Field | Meaning |
| --- | --- |
| `voice` | The `id` of a voice of the list. |
| `text` | One sentence, of 2,000 bytes or less in UTF-8, and of 510 sounds or less. |
| `ipa` | [The sounds of some words](#the-sounds-of-a-word) of the text. The list can be empty, and the field is optional. |

| Answer | Meaning |
| --- | --- |
| `200`, `audio/wav` | The sound: a WAV file with 16-bit PCM, one channel, 24 kHz. The header `Speech-Cost-Dollars` has the cost of the sentence in US dollars: `0`. |
| `400` and a text | The JSON is not correct, or the server does not have the voice. |
| `415` and a text | The content type is not JSON. So a web page of another site cannot use a server on your computer. |
| `422` and a text | The model cannot speak this sentence: it is empty or too long, or `ipa` is not correct, for example. |
| `500` and a text | A defect of the server. |

The model has no random part, so a sentence gives the same audio each time.

### The sounds of a word

The server reads the text itself. When it says a word incorrectly, a name for example, give the sounds of the word in `ipa`:

```json
{
  "voice": "kokoro/emma",
  "text": "Siobhan, the owner, sold it.",
  "ipa": [{ "word": 1, "sounds": "ʃɪˈvɔːn" }]
}
```

| Field | Meaning |
| --- | --- |
| `word` | The place of the word in `text`, from 1. The words are the parts between the spaces, also a part with no letter, such as `→` or `24/7`. |
| `sounds` | All the sounds of the word, in the standard [International Phonetic Alphabet](https://en.wikipedia.org/wiki/International_Phonetic_Alphabet) (IPA), with no `/` around them. A space is between two spoken words: `ˈdʒeɪsən ˈlaɪnz` for `JSONL`. |

- The marks around the word stay: the comma of the example is still a pause.
- Put a stress mark (`ˈ` or `ˌ`) before its syllable, as in a dictionary. A word of one syllable with no stress mark is weak, as "the" is. Write `ˈwɪn` for a name.
- The sounds are those of British English. `oʊ` is the British `əʊ`: `ˈɡoʊt` and `ˈɡəʊt` have the same sound.
- `r` and `ɹ`, `g` and `ɡ`, and `e` and `ɛ` (as in "bed") are the same. `dʒ` and `tʃ` can have a tie: `t͡ʃ`.
- A consonant that is a syllable has its mark: `ˈbʌtn̩` for "button". A full stop between two syllables has no sound.
- For a sound that British English does not have, such as the American `ɑ` of `ˈbɑt`, the answer is a `422`. Its text names the sound, and lists those that you can use.
- A place that is not in the text, and two items for one place, also get a `422`.

## Licenses

| Part | License |
| --- | --- |
| The server | [MIT](LICENSE) |
| Its runtime, [`rten`](https://crates.io/crates/rten) | MIT or Apache-2.0 |
| The code that reads the text, [`aula-voice-g2p`](https://github.com/lucasavila00/aula/tree/main/crates/aula-voice-g2p) | MIT |
| Kokoro-82M: the model of the speech and its voices | [Apache-2.0](https://huggingface.co/hexgrad/Kokoro-82M) |
| The model that reads the text, `g2p_en` of aula-voice | [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) |

[NOTICE](NOTICE) has the authors and the sources. The server does not use eSpeak NG. The image has only the server: the models are downloads.

## For contributors

Install Rust with [rustup](https://rustup.rs), and the C compiler of musl (`musl-tools` on Debian and Ubuntu).

```bash
cargo test                                # the server, with the real model
cargo build --release
docker build --tag kokoro-native-en .     # the image, from the release build
tests/image.sh                            # the image lists its voices and speaks
```

The tests keep the files of the models and of the voices in the folder `voices/`.

CI runs these steps on each pull request. A push to `main` also publishes the image, with the tags `latest` and the SHA of the commit.
