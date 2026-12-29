#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod download;
mod paragraphs;
mod speech;

use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use audio::Microphone;
use paragraphs::Paragraphs;
use speech::{Model, Transcriber};

const MODEL_FILE: &str = "Haas-629M-ja-v1.5-Q4_K.gguf";

/// Everything recognition does goes through one thread in this order, so a
/// stop always lands after every piece of audio already sent.
enum Msg {
    /// The model file has arrived; try loading it again.
    Load,
    Start(String),
    Audio(Vec<f32>),
    Stop,
    Quit,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "lowercase")]
enum ModelState {
    Loading,
    Missing,
    Downloading(u8),
    Ready,
    Failed(String),
}

#[derive(Clone, Serialize)]
struct Caption<'a> {
    from: usize,
    items: &'a [String],
}

struct Speech {
    tx: Sender<Msg>,
    model: Mutex<ModelState>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

#[tauri::command]
fn model_state(s: State<Speech>) -> ModelState {
    s.model.lock().unwrap().clone()
}

#[tauri::command]
fn start(keywords: String, s: State<Speech>) {
    let _ = s.tx.send(Msg::Start(keywords));
}

#[tauri::command]
fn stop(s: State<Speech>) {
    let _ = s.tx.send(Msg::Stop);
}

/// Called only when the user presses the download button: nothing leaves the
/// PC without their say.
#[tauri::command]
fn download_model(app: AppHandle, s: State<Speech>) {
    {
        let mut state = s.model.lock().unwrap();
        if !matches!(*state, ModelState::Missing) {
            return;
        }
        *state = ModelState::Downloading(0);
    }
    let _ = app.emit("model", ModelState::Downloading(0));
    let tx = s.tx.clone();
    std::thread::spawn(move || {
        let path = model_path(&app);
        let mut shown = 0;
        let fetched = download::fetch(Path::new(&path), |done| {
            let percent = (done * 100 / download::SIZE) as u8;
            if percent != shown {
                shown = percent;
                set_model(&app, ModelState::Downloading(percent));
            }
        });
        match fetched {
            Ok(()) => {
                let _ = tx.send(Msg::Load);
            }
            Err(e) => {
                set_model(&app, ModelState::Missing);
                let _ = app.emit("error", format!("モデルをダウンロードできませんでした: {e}"));
            }
        }
    });
}

fn set_model(app: &AppHandle, state: ModelState) {
    *app.state::<Speech>().model.lock().unwrap() = state.clone();
    let _ = app.emit("model", state);
}

fn model_path(app: &AppHandle) -> String {
    std::env::var("MIKOTOBA_MODEL").unwrap_or_else(|_| {
        let dir = app.path().app_data_dir().unwrap_or_default();
        dir.join(MODEL_FILE).to_string_lossy().into_owned()
    })
}

struct Live<'m> {
    transcriber: Transcriber<'m>,
    paragraphs: Paragraphs,
    _microphone: Option<Microphone>,
}

impl Live<'_> {
    fn show(&mut self, app: &AppHandle, new: Result<String, String>) {
        match new {
            Ok(new) if !new.is_empty() => {
                let from = self.paragraphs.append(&new);
                let _ = app.emit("caption", Caption { from, items: &self.paragraphs.items[from..] });
            }
            Ok(_) => {}
            Err(e) => {
                let _ = app.emit("error", e);
            }
        }
    }
}

fn run(app: AppHandle, tx: Sender<Msg>, rx: Receiver<Msg>) {
    let Some(model) = load(&app, &rx) else { return };
    set_model(&app, ModelState::Ready);
    let demo = std::env::var("MIKOTOBA_DEMO").ok();
    if demo.is_some() {
        let _ = tx.send(Msg::Start(std::env::var("MIKOTOBA_KEYWORDS").unwrap_or_default()));
    }

    let mut live: Option<Live> = None;
    for msg in rx {
        match msg {
            Msg::Start(keywords) => {
                live = None;
                let microphone = match &demo {
                    Some(file) => play(file, tx.clone()).map(|()| None),
                    None => {
                        let tx = tx.clone();
                        Microphone::start(move |a| {
                            let _ = tx.send(Msg::Audio(a));
                        })
                        .map(Some)
                    }
                };
                match microphone {
                    Ok(microphone) => {
                        live = Some(Live {
                            transcriber: Transcriber::new(&model, &keywords),
                            paragraphs: Paragraphs::default(),
                            _microphone: microphone,
                        });
                        let _ = app.emit("live", ());
                    }
                    Err(e) => {
                        let _ = app.emit("error", e);
                    }
                }
            }
            Msg::Audio(audio) => {
                if let Some(l) = live.as_mut() {
                    let new = l.transcriber.feed(&audio);
                    l.show(&app, new);
                }
            }
            Msg::Stop => {
                if let Some(mut l) = live.take() {
                    l._microphone = None;
                    let rest = l.transcriber.finish();
                    l.show(&app, rest);
                    if demo.is_some() {
                        println!("demo: {}", l.paragraphs.items.join(" / "));
                    }
                }
                let _ = app.emit("ended", ());
            }
            Msg::Load => {}
            Msg::Quit => break,
        }
    }
    // The model must be freed before the process exits: ggml on Metal aborts otherwise.
    drop(live);
    drop(model);
}

/// Waits until the model loads, offering a download while there is no file.
fn load(app: &AppHandle, rx: &Receiver<Msg>) -> Option<Model> {
    loop {
        let path = model_path(app);
        if Path::new(&path).exists() {
            set_model(app, ModelState::Loading);
            match Model::load(&path) {
                Ok(m) => return Some(m),
                Err(e) => set_model(app, ModelState::Failed(format!("{e}\n{path}"))),
            }
        } else {
            set_model(app, ModelState::Missing);
        }
        loop {
            match rx.recv() {
                Ok(Msg::Load) => break,
                Ok(Msg::Quit) | Err(_) => return None,
                Ok(_) => {}
            }
        }
    }
}

/// `MIKOTOBA_DEMO=talk.wav`: plays a recording in at real-time pace instead of
/// the microphone, for checking the screen without anyone speaking.
fn play(file: &str, tx: Sender<Msg>) -> Result<(), String> {
    let samples = audio::read_wav(file)?;
    std::thread::spawn(move || {
        for piece in samples.chunks(1_600) {
            if tx.send(Msg::Audio(piece.to_vec())).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = tx.send(Msg::Stop);
    });
    Ok(())
}

fn main() {
    let (tx, rx) = channel();
    tauri::Builder::default()
        .manage(Speech { tx: tx.clone(), model: Mutex::new(ModelState::Loading), worker: Mutex::new(None) })
        .setup(move |app| {
            let handle = app.handle().clone();
            let worker = std::thread::spawn(move || run(handle, tx, rx));
            *app.state::<Speech>().worker.lock().unwrap() = Some(worker);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![model_state, download_model, start, stop])
        .build(tauri::generate_context!())
        .expect("failed to build the app")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                let s = app.state::<Speech>();
                let _ = s.tx.send(Msg::Quit);
                let worker = s.worker.lock().unwrap().take();
                if let Some(w) = worker {
                    let _ = w.join();
                }
            }
        });
}
