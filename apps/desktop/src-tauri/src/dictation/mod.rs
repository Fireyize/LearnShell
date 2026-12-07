//! Dictation: the microphone records until the learner stops it, the speech is cut into pieces at
//! pauses, and each piece is turned into text on this computer while the learner keeps talking.
//! Nothing is sent anywhere: the text goes into the box the learner dictates into.

pub mod engine;
mod mic;
mod model;

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::Receiver,
    },
    thread,
};

use serde::Serialize;

/// What a dictation reports, in order.
#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Heard {
    /// The text of the next piece of speech.
    Text { text: String },
    /// The model isn't on this computer yet and is being downloaded.
    Downloading,
    /// The download finished.
    Downloaded,
    /// Why the dictation stopped early. The text so far stays.
    Problem { message: String },
    /// The last piece is written; a new dictation can start.
    Done,
}

/// The dictation running now, if one is.
pub struct Dictation {
    /// Set to stop the running dictation's recording; empty once its last piece is written.
    stop: Arc<Mutex<Option<Arc<AtomicBool>>>>,
    /// Where the model is downloaded when Handy doesn't have it.
    models: PathBuf,
    /// The model file once checked, so it's checked once per start of the app.
    model: Arc<Mutex<Option<PathBuf>>>,
}

impl Dictation {
    pub fn new(models: PathBuf) -> Self {
        Self {
            stop: Arc::default(),
            models,
            model: Arc::default(),
        }
    }

    /// Starts recording and reports each piece's text through `on_heard`, ending with
    /// [`Heard::Done`]. Fails at once when the microphone can't be opened.
    pub fn start(&self, on_heard: impl Fn(Heard) + Send + 'static) -> Result<(), String> {
        let mut running = self.stop.lock().expect("dictation lock");
        if running.is_some() {
            return Err("The last dictation is still being written down.".into());
        }
        let stop = Arc::new(AtomicBool::new(false));
        let pieces = mic::record(stop.clone())?;
        *running = Some(stop.clone());

        let running = self.stop.clone();
        let models = self.models.clone();
        let checked = self.model.clone();
        thread::spawn(move || {
            if let Err(message) = write_down(&pieces, &checked, &models, &on_heard) {
                stop.store(true, Ordering::Relaxed);
                on_heard(Heard::Problem { message });
            }
            *running.lock().expect("dictation lock") = None;
            on_heard(Heard::Done);
        });
        Ok(())
    }

    /// Stops recording; the pieces not written yet still are.
    pub fn stop(&self) {
        if let Some(stop) = &*self.stop.lock().expect("dictation lock") {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

/// Writes down each piece as it arrives, until the last.
fn write_down(
    pieces: &Receiver<Vec<f32>>,
    checked: &Mutex<Option<PathBuf>>,
    models: &Path,
    on_heard: &impl Fn(Heard),
) -> Result<(), String> {
    let model = checked_model(checked, models, on_heard)?;
    let mut engine = engine::Engine::start(&model)?;
    for piece in pieces {
        let text = engine.transcribe(&piece)?;
        if !text.is_empty() {
            on_heard(Heard::Text { text });
        }
    }
    Ok(())
}

fn checked_model(
    checked: &Mutex<Option<PathBuf>>,
    models: &Path,
    on_heard: &impl Fn(Heard),
) -> Result<PathBuf, String> {
    if let Some(path) = checked.lock().expect("model lock").clone() {
        return Ok(path);
    }
    let mut downloaded = false;
    let path = tauri::async_runtime::block_on(model::find_or_download(models, || {
        downloaded = true;
        on_heard(Heard::Downloading);
    }))?;
    if downloaded {
        on_heard(Heard::Downloaded);
    }
    *checked.lock().expect("model lock") = Some(path.clone());
    Ok(path)
}
