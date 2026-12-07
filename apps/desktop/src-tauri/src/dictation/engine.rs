//! Speech to text with transcribe.cpp, in a second copy of the app started for one dictation. That
//! copy runs at below-normal priority on half the cores, on the CPU only, and gives all its memory
//! back when it ends with the dictation.
//!
//! The app talks to it through its standard input and output: each piece of speech goes in as its
//! sample count (u32) and 16 kHz mono samples (f32), little-endian; each answer comes back as one
//! line of JSON, `{"Ok": text}` or `{"Err": why}`. The first line says whether the model loaded.

use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

use transcribe_cpp::{Backend, Model, ModelOptions, RunOptions, SessionOptions};

/// The argument that starts the app as the speech engine, followed by the model's path.
pub const ARG: &str = "--transcribe";

/// The engine, running for one dictation.
pub struct Engine {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Engine {
    /// Starts the engine and waits until it has loaded `model`.
    pub fn start(model: &Path) -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let mut command = Command::new(exe);
        command
            .arg(ARG)
            .arg(model)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
            command.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
        }
        let mut child = command
            .spawn()
            .map_err(|error| format!("Couldn't start the speech engine: {error}"))?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err("Couldn't start the speech engine.".into());
        };
        let mut engine = Self {
            child,
            input,
            output: BufReader::new(output),
        };
        engine.answer()?;
        Ok(engine)
    }

    /// The text of one piece of speech: 16 kHz mono samples.
    pub fn transcribe(&mut self, samples: &[f32]) -> Result<String, String> {
        self.input
            .write_all(&frame(samples)?)
            .and_then(|()| self.input.flush())
            .map_err(|_| "The speech engine stopped.".to_string())?;
        self.answer()
    }

    fn answer(&mut self) -> Result<String, String> {
        let mut line = String::new();
        match self.output.read_line(&mut line) {
            Ok(0) | Err(_) => Err("The speech engine stopped.".into()),
            Ok(_) => serde_json::from_str::<Result<String, String>>(&line)
                .map_err(|error| error.to_string())?,
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Runs the engine: loads the model named after [`ARG`], then answers each piece on standard
/// input until it closes.
pub fn serve(model: &Path) {
    let mut output = std::io::stdout().lock();
    let mut say = |answer: Result<String, String>| {
        serde_json::to_writer(&mut output, &answer)
            .ok()
            .and_then(|()| writeln!(output).ok())
            .and_then(|()| output.flush().ok())
            .is_some()
    };
    let mut session = match load(model) {
        Ok(session) => session,
        Err(error) => {
            say(Err(format!("Couldn't load the speech model: {error}")));
            return;
        }
    };
    if !say(Ok(String::new())) {
        return;
    }
    let mut input = std::io::stdin().lock();
    while let Some(samples) = piece(&mut input) {
        let text = session
            .run(&samples, &RunOptions::default())
            .map(|transcript| transcript.text.trim().to_owned())
            .map_err(|error| format!("Couldn't write down what was said: {error}"));
        if !say(text) {
            return;
        }
    }
}

fn load(model: &Path) -> Result<transcribe_cpp::Session, transcribe_cpp::Error> {
    let options = ModelOptions {
        backend: Backend::Cpu,
        ..ModelOptions::default()
    };
    let cores = std::thread::available_parallelism().map_or(2, std::num::NonZero::get);
    Model::load_with(model, &options)?.session_with(&SessionOptions {
        n_threads: i32::try_from(cores / 2).unwrap_or(1).max(1),
        ..SessionOptions::default()
    })
}

/// One piece of speech as it goes to the engine.
fn frame(samples: &[f32]) -> Result<Vec<u8>, String> {
    let count = u32::try_from(samples.len()).map_err(|error| error.to_string())?;
    let mut bytes = Vec::with_capacity(4 + samples.len() * 4);
    bytes.extend(count.to_le_bytes());
    bytes.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    Ok(bytes)
}

/// The next piece of speech on standard input, or `None` once it closes.
fn piece(input: &mut impl Read) -> Option<Vec<f32>> {
    let mut count = [0; 4];
    input.read_exact(&mut count).ok()?;
    let mut bytes = vec![0; u32::from_le_bytes(count) as usize * 4];
    input.read_exact(&mut bytes).ok()?;
    let (samples, _) = bytes.as_chunks::<4>();
    Some(
        samples
            .iter()
            .map(|sample| f32::from_le_bytes(*sample))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_arrive_as_sent() {
        let mut sent = frame(&[0.5, -0.25]).unwrap();
        sent.extend(frame(&[]).unwrap());
        let mut input = &sent[..];
        assert_eq!(piece(&mut input), Some(vec![0.5, -0.25]));
        assert_eq!(piece(&mut input), Some(vec![]));
        assert_eq!(piece(&mut input), None);
    }

    /// Uses Handy's copy of the model, or downloads it (about 700 MB) into the temp folder.
    #[test]
    #[ignore = "needs the speech model"]
    fn writes_down_a_recording() {
        let folder = std::env::temp_dir().join("learnshell-speech-model");
        let model =
            tauri::async_runtime::block_on(super::super::model::find_or_download(&folder, || {}))
                .unwrap();
        let clip = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fellow-americans.wav");
        let samples: Vec<f32> = hound::WavReader::open(clip)
            .unwrap()
            .samples::<i16>()
            .map(|sample| f32::from(sample.unwrap()) / 32768.0)
            .collect();
        let text = load(&model)
            .unwrap()
            .run(&samples, &RunOptions::default())
            .unwrap()
            .text;
        assert!(
            text.to_lowercase().contains("my fellow americans"),
            "{text}"
        );
    }
}
