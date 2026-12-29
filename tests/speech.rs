//! Requests to the server, with the real model. The files are in the folder `voices/` of the repository. The server
//! downloads those that are not there.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};

/// The bytes of the header of a WAV file, before its samples.
const HEADER: usize = 44;

struct Server {
    process: Child,
    address: String,
    http: Client,
}

impl Server {
    fn start() -> Self {
        let mut process = Command::new(env!("CARGO_BIN_EXE_kokoro-native-en"))
            .arg("127.0.0.1:0")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/voices"))
            .stdout(Stdio::piped())
            .spawn()
            .expect("the server starts");
        let lines = BufReader::new(process.stdout.take().expect("its output")).lines();
        let address = lines
            .map(|line| line.expect("a line"))
            .find_map(|line| line.strip_prefix("listening on ").map(str::to_owned))
            .expect("the server listens");
        // The address is HTTP: no certificates.
        let http = Client::builder().tls_backend_preconfigured(no_tls()).build().expect("a client");
        Self { process, address, http }
    }

    async fn wav(&self, voice: &str, text: &str) -> Vec<u8> {
        self.sound(json!({ "voice": voice, "text": text })).await
    }

    async fn sound(&self, asked: Value) -> Vec<u8> {
        let url = format!("{}/speech", self.address);
        let answer = self.http.post(url).json(&asked).send().await.expect("an answer");
        assert_eq!(answer.status(), StatusCode::OK, "{:?}", answer.text().await);
        assert_eq!(answer.headers()[header::CONTENT_TYPE], "audio/wav");
        assert_eq!(answer.headers()["speech-cost-dollars"], "0");
        answer.bytes().await.expect("a body").to_vec()
    }

    /// The status and the text of a request that gets no speech.
    async fn refused(&self, content_type: &str, body: String) -> (StatusCode, String) {
        let request = self.http.post(format!("{}/speech", self.address));
        let request = request.header(header::CONTENT_TYPE, content_type).body(body);
        let answer = request.send().await.expect("an answer");
        (answer.status(), answer.text().await.expect("text"))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.process.kill().expect("the server stops");
        self.process.wait().expect("the server ended");
    }
}

fn no_tls() -> rustls::ClientConfig {
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    rustls::ClientConfig::builder_with_provider(provider.into())
        .with_safe_default_protocol_versions()
        .expect("the versions of TLS")
        .with_root_certificates(rustls::RootCertStore::empty())
        .with_no_client_auth()
}

/// Checks that `wav` is 24 kHz, mono, 16-bit PCM, and has the sound of a sentence of some words.
fn is_speech(wav: &[u8]) {
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(wav[20..24], [1, 0, 1, 0], "PCM, mono");
    assert_eq!(wav[24..28], 24_000_u32.to_le_bytes());
    assert_eq!(wav[34..36], [16, 0]);
    let (samples, _) = wav[HEADER..].as_chunks::<2>();
    let samples = samples.iter().map(|bytes| f64::from(i16::from_le_bytes(*bytes)) / 32768.0);
    let count = samples.len() as f64;
    let seconds = count / 24_000.0;
    assert!((1.5..6.0).contains(&seconds), "{seconds} s");
    let loudness = 10.0 * (samples.map(|x| x * x).sum::<f64>() / count).log10();
    assert!((-35.0..-10.0).contains(&loudness), "{loudness} dBFS");
}

/// One test, because each server loads the model and all the voices.
#[tokio::test]
async fn the_server_speaks_its_voices() {
    let server = Server::start();
    let health =
        server.http.get(format!("{}/health", server.address)).send().await.expect("an answer");
    assert_eq!(health.status(), StatusCode::OK);

    let voices = server.http.get(format!("{}/voices", server.address)).send().await;
    let voices: Value = voices.expect("an answer").json().await.expect("JSON");
    let voices = voices["voices"].as_array().expect("a list");
    assert_eq!(voices.len(), 7);
    assert_eq!(
        voices.iter().find(|voice| voice["id"] == "kokoro/emma"),
        Some(&json!({
            "id": "kokoro/emma",
            "name": "Emma",
            "gender": "female",
            "locale": "en-GB",
            "description": "A woman with a voice of medium pitch. The authors of Kokoro give it their best grade of these voices (B-): use it first.",
            "dollarsPerMinute": 0,
            "version": "1",
        }))
    );

    // Three sentences at the same time.
    let sentence = "The derivative is the slope of the curve at one point.";
    let (first, bank, light) = tokio::join!(
        server.wav("kokoro/emma", sentence),
        server.wav("kokoro/emma", "A bank keeps a part of each deposit as a reserve."),
        server.wav("kokoro/emma", "The light of the sun takes eight minutes to reach us."),
    );
    for wav in [&first, &bank, &light] {
        is_speech(wav);
    }

    // The same sentence gives the same audio, also two times at the same time.
    let (second, third) =
        tokio::join!(server.wav("kokoro/emma", sentence), server.wav("kokoro/emma", sentence));
    assert!(first == second && first == third);

    let json = "application/json";
    let asked = |voice: &str, text: &str| json!({ "voice": voice, "text": text }).to_string();
    let (status, why) = server.refused("text/plain", asked("kokoro/emma", sentence)).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert!(why.contains("application/json"), "{why}");
    // JSON that is not complete, and JSON with no text.
    for (body, part) in [("{", "EOF"), (r#"{ "voice": "kokoro/emma" }"#, "missing field `text`")] {
        let (status, why) = server.refused(json, body.to_owned()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(why.contains(part), "{why}");
    }
    assert_eq!(
        server.refused(json, asked("kokoro/nobody", sentence)).await,
        (
            StatusCode::BAD_REQUEST,
            "no voice \"kokoro/nobody\": GET /voices has the list".to_owned()
        )
    );
    // Sentences that the model cannot speak.
    for (text, why) in [
        (" ", "the text has no words"),
        (&"word ".repeat(500), "the sentence has 2500 bytes, and the limit is 2000"),
    ] {
        assert_eq!(
            server.refused(json, asked("kokoro/emma", text)).await,
            (StatusCode::UNPROCESSABLE_ENTITY, why.to_owned())
        );
    }

    // The sounds of one word.
    let with = |text: &str, ipa: Value| json!({ "voice": "kokoro/emma", "text": text, "ipa": ipa });
    let name = "Mr Nguyen, the owner, sold it.";
    let read = server.wav("kokoro/emma", name).await;
    for no_list in [json!([]), Value::Null] {
        assert!(read == server.sound(with(name, no_list)).await, "no list is an empty list");
    }
    let given =
        async |sounds| server.sound(with(name, json!([{ "word": 2, "sounds": sounds }]))).await;
    let weak = given("wɪn").await;
    is_speech(&weak);
    assert!(read != weak);
    // Two ways to write the same sounds.
    for (one, other) in [
        ("ʃɪˈvɔːn", "ʃɪvˈɔːn"),
        ("ˈdʒreɪl.ə", "ʤɹˈeɪlə"),
        ("ˈt\u{35c}ʃɜːt\u{361}ʃ", "ˈtʃɜːtʃ"),
        ("ˈbʌtn\u{329}", "ˈbʌtən"),
        ("ˈgoʊt", "ˈɡəʊt"),
        ("ˈbeə", "ˈbɛə"),
    ] {
        assert!(given(one).await == given(other).await, "{one} is {other}");
    }

    // The example of the README, a word with two spoken words, and words with no letter.
    let goes = "From A to B it goes.";
    for (text, word, sounds) in [
        ("Siobhan, the owner, sold it.", 1, "ʃɪˈvɔːn"),
        ("Each line of a JSONL file is an object.", 5, "ˈdʒeɪsən ˈlaɪnz"),
        ("The shop is open 24/7 for all.", 5, "ˌtwenti fɔː ˈsevən"),
        (goes, 3, "ˈtuː"),
    ] {
        is_speech(&server.sound(with(text, json!([{ "word": word, "sounds": sounds }]))).await);
    }
    let to = json!([{ "word": 3, "sounds": "ˈtuː" }]);
    let arrow = server.sound(with("From A → B it goes.", to.clone())).await;
    assert!(arrow == server.sound(with(goes, to.clone())).await);
    is_speech(&server.sound(with("From A ... B it goes.", to)).await);

    for (ipa, why) in [
        (json!([{ "word": 2, "sounds": "ˈbɑt" }]), "British English has no sound \"ɑ\". "),
        (json!([{ "word": 2, "sounds": "WIN" }]), "British English has no sound \"W\". "),
        (json!([{ "word": 2, "sounds": "wˈ" }]), "the last stress mark of \"wˈ\" has no vowel"),
        (json!([{ "word": 2, "sounds": "" }]), "there are no sounds"),
        (json!([{ "word": 0, "sounds": "wɪn" }]), "the word 0, and the text has 6 words"),
        (json!([{ "word": 7, "sounds": "wɪn" }]), "the word 7, and the text has 6 words"),
        (
            json!([{ "word": 2, "sounds": "wɪn" }, { "word": 2, "sounds": "wɪn" }]),
            "the word 2 two times",
        ),
    ] {
        let (status, text) = server.refused(json, with(name, ipa).to_string()).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(text.contains(why), "{text}");
    }
}
