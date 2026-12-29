//! A speech server: the British voices of Kokoro on a Linux x86-64 CPU. README.md has its arguments and its
//! requests.

mod files;
mod sounds;
mod speech;
mod voices;

use std::error::Error;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::{env, thread};

use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::Semaphore;

use crate::files::Folder;
use crate::speech::{Given, Refused, Speech};
use crate::voices::{VOICES, Voice};

/// The allocator of musl has one lock for all the threads, and the runtime allocates for each tensor.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// The header with the cost of a sentence, in US dollars. This server is free.
const COST: &str = "speech-cost-dollars";

/// Why the server does not start.
type Failure = Box<dyn Error + Send + Sync>;

fn main() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("kokoro-native-en: {error}");
            ExitCode::FAILURE
        }
    }
}

fn start() -> Result<(), Failure> {
    let mut args = env::args_os().skip(1);
    let (Some(address), Some(folder), None) = (args.next(), args.next(), args.next()) else {
        return Err("usage: kokoro-native-en <address> <folder>".into());
    };
    let address = address.to_string_lossy();
    let address: SocketAddr = address.parse().map_err(|error| format!("{address}: {error}"))?;
    let threads = thread::available_parallelism()?.get();
    tokio::runtime::Builder::new_multi_thread().enable_all().build()?.block_on(serve(
        address,
        Folder::new(PathBuf::from(folder))?,
        threads,
    ))
}

struct Server {
    speech: Speech,
    /// One permit for each sentence at the same time. It gives them in the order of the requests.
    turns: Arc<Semaphore>,
}

async fn serve(address: SocketAddr, folder: Folder, threads: usize) -> Result<(), Failure> {
    let speech = Speech::load(&folder).await?;
    let app = Router::new()
        .route("/health", get(async || "ok"))
        .route("/voices", get(async || Json(Voices { voices: &VOICES })))
        .route("/speech", post(speak))
        .with_state(Arc::new(Server { speech, turns: Arc::new(Semaphore::new(threads)) }));
    let listener = TcpListener::bind(address).await?;
    let mut stop = signal(SignalKind::terminate())?;
    println!("listening on http://{}", listener.local_addr()?);
    // The first process of a container gets no default action for SIGTERM.
    let stopped = async move {
        stop.recv().await;
    };
    axum::serve(listener, app).with_graceful_shutdown(stopped).await?;
    Ok(())
}

/// The answer of `GET /voices`.
#[derive(Serialize)]
struct Voices {
    voices: &'static [Voice],
}

/// The body of `POST /speech`.
#[derive(Deserialize)]
struct Asked {
    voice: String,
    text: String,
    /// The words that get other sounds. No list is an empty list.
    #[serde(default)]
    ipa: Option<Vec<Given>>,
}

async fn speak(
    State(server): State<Arc<Server>>,
    asked: Result<Json<Asked>, JsonRejection>,
) -> Response {
    let asked = match asked {
        Ok(Json(asked)) => asked,
        // axum gives 422 for this one, but here 422 is only for a sentence that the model cannot speak.
        Err(JsonRejection::JsonDataError(error)) => {
            return (StatusCode::BAD_REQUEST, error.body_text()).into_response();
        }
        // 415 for another content type: a web page of another site then cannot use a server on the same computer.
        Err(error) => return error.into_response(),
    };
    // A caller that goes away leaves the queue: axum drops this function.
    let Ok(turn) = Arc::clone(&server.turns).acquire_owned().await else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let spoken = tokio::task::spawn_blocking(move || {
        // The work does not stop when its caller goes away: it keeps its turn to its end.
        let _turn = turn;
        server.speech.say(&asked.voice, &asked.text, &asked.ipa.unwrap_or_default())
    });
    match spoken.await {
        Ok(Ok(wav)) => {
            ([(header::CONTENT_TYPE.as_str(), "audio/wav"), (COST, "0")], wav).into_response()
        }
        Ok(Err(Refused::Voice(why))) => (StatusCode::BAD_REQUEST, why).into_response(),
        Ok(Err(Refused::Sentence(why))) => (StatusCode::UNPROCESSABLE_ENTITY, why).into_response(),
        Ok(Err(Refused::Server(why))) => (StatusCode::INTERNAL_SERVER_ERROR, why).into_response(),
        Err(error) => (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response(),
    }
}
