//! Records the default microphone until stopped, and hands the speech on in pieces cut at a pause,
//! about a minute each, as 16 kHz mono samples.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
    time::Duration,
};

use cpal::{
    FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

/// The sample rate the speech model listens at.
pub const RATE: u32 = 16_000;
/// How often the recording is looked at.
const TICK: Duration = Duration::from_millis(100);
/// After this many seconds a piece ends at the next pause.
const PIECE_MIN_SECS: u32 = 45;
/// A piece ends here even without a pause.
const PIECE_MAX_SECS: u32 = 90;
/// Below this loudness (root mean square), a tick counts as quiet.
const QUIET_LEVEL: f32 = 0.01;
/// This many quiet ticks in a row make a pause.
const QUIET_TICKS: u32 = 3;

/// Starts recording on a thread of its own until `stop` is set. The pieces arrive in order, the
/// last one once recording stops.
pub fn record(stop: Arc<AtomicBool>) -> Result<Receiver<Vec<f32>>, String> {
    let (opened, open_result) = mpsc::channel();
    let (pieces, received) = mpsc::channel();
    thread::spawn(move || {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let (stream, rate) = match open(heard.clone()) {
            Ok(open) => {
                let _ = opened.send(Ok(()));
                open
            }
            Err(error) => {
                let _ = opened.send(Err(error));
                return;
            }
        };
        let mut cutter = Cutter::new(rate);
        let take = || std::mem::take(&mut *heard.lock().expect("microphone lock"));
        while !stop.load(Ordering::Relaxed) {
            thread::sleep(TICK);
            if let Some(piece) = cutter.push(&take()) {
                let _ = pieces.send(piece);
            }
        }
        drop(stream);
        for piece in cutter.push(&take()).into_iter().chain(cutter.finish()) {
            let _ = pieces.send(piece);
        }
    });
    open_result
        .recv()
        .map_err(|_| "Couldn't open the microphone.".to_string())??;
    Ok(received)
}

/// Opens the default microphone; what it hears is added to `heard` as mono samples at the returned
/// sample rate.
fn open(heard: Arc<Mutex<Vec<f32>>>) -> Result<(Stream, u32), String> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("No microphone found.")?;
    let supported = device
        .default_input_config()
        .map_err(|error| format!("Couldn't open the microphone: {error}"))?;
    let config: StreamConfig = supported.config();
    let stream = match supported.sample_format() {
        SampleFormat::F32 => listen::<f32>(&device, &config, heard),
        SampleFormat::I16 => listen::<i16>(&device, &config, heard),
        SampleFormat::I32 => listen::<i32>(&device, &config, heard),
        SampleFormat::U16 => listen::<u16>(&device, &config, heard),
        other => {
            return Err(format!(
                "The microphone records {other:?} samples, which LearnShell can't read."
            ));
        }
    }
    .and_then(|stream| stream.play().map(|()| stream))
    .map_err(|error| format!("Couldn't open the microphone: {error}"))?;
    Ok((stream, config.sample_rate))
}

fn listen<T: SizedSample>(
    device: &cpal::Device,
    config: &StreamConfig,
    heard: Arc<Mutex<Vec<f32>>>,
) -> Result<Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels).max(1);
    #[allow(clippy::cast_precision_loss)]
    let share = 1.0 / channels as f32;
    device.build_input_stream(
        *config,
        move |data: &[T], _: &_| {
            heard
                .lock()
                .expect("microphone lock")
                .extend(data.chunks(channels).map(|frame| {
                    frame
                        .iter()
                        .map(|&sample| f32::from_sample(sample))
                        .sum::<f32>()
                        * share
                }));
        },
        |_| {},
        None,
    )
}

/// Collects the recording and cuts it into pieces.
struct Cutter {
    rate: u32,
    piece: Vec<f32>,
    /// Quiet ticks in a row.
    quiet: u32,
}

impl Cutter {
    fn new(rate: u32) -> Self {
        Self {
            rate,
            piece: Vec::new(),
            quiet: 0,
        }
    }

    /// Adds one tick's recording, and returns the piece when this ends one.
    fn push(&mut self, heard: &[f32]) -> Option<Vec<f32>> {
        if heard.is_empty() {
            return None;
        }
        self.piece.extend_from_slice(heard);
        self.quiet = if loudness(heard) < QUIET_LEVEL {
            self.quiet + 1
        } else {
            0
        };
        let seconds = self.piece.len() / self.rate as usize;
        let paused = seconds >= PIECE_MIN_SECS as usize && self.quiet >= QUIET_TICKS;
        if paused || seconds >= PIECE_MAX_SECS as usize {
            self.finish()
        } else {
            None
        }
    }

    /// The piece so far, at the model's sample rate, if anything was recorded.
    fn finish(&mut self) -> Option<Vec<f32>> {
        let piece = std::mem::take(&mut self.piece);
        self.quiet = 0;
        (!piece.is_empty()).then(|| resample(&piece, self.rate))
    }
}

#[allow(clippy::cast_precision_loss)]
fn loudness(samples: &[f32]) -> f32 {
    (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
}

/// Brings `samples` from `rate` to [`RATE`]: each new sample is the average of the old ones it
/// covers, which also filters out the sounds too high for the new rate.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn resample(samples: &[f32], rate: u32) -> Vec<f32> {
    if rate == RATE {
        return samples.to_vec();
    }
    let step = f64::from(rate) / f64::from(RATE);
    let count = (samples.len() as f64 / step) as usize;
    (0..count)
        .map(|index| {
            let start = (index as f64 * step) as usize;
            let end = (((index + 1) as f64 * step) as usize).clamp(start + 1, samples.len());
            samples[start..end].iter().sum::<f32>() / (end - start) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK_SAMPLES: usize = RATE as usize / 10;

    /// Feeds `seconds` of ticks at `level` and returns the pieces that came out.
    fn feed(cutter: &mut Cutter, seconds: usize, level: f32) -> Vec<Vec<f32>> {
        (0..seconds * 10)
            .filter_map(|_| cutter.push(&[level; TICK_SAMPLES]))
            .collect()
    }

    #[test]
    fn cuts_at_the_first_pause_after_the_minimum() {
        let mut cutter = Cutter::new(RATE);
        assert_eq!(feed(&mut cutter, 30, 0.1), Vec::<Vec<f32>>::new());
        assert!(
            feed(&mut cutter, 1, 0.0).is_empty(),
            "a pause before the minimum doesn't cut"
        );
        assert_eq!(feed(&mut cutter, 20, 0.1), Vec::<Vec<f32>>::new());
        let pieces = feed(&mut cutter, 1, 0.0);
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].len(), (51 * 10 + 3) * TICK_SAMPLES);
    }

    #[test]
    fn cuts_without_a_pause_at_the_maximum() {
        let mut cutter = Cutter::new(RATE);
        let pieces = feed(&mut cutter, 200, 0.1);
        assert_eq!(pieces.len(), 2);
        assert_eq!(pieces[0].len(), PIECE_MAX_SECS as usize * RATE as usize);
        assert_eq!(
            cutter.finish().map(|rest| rest.len()),
            Some(20 * RATE as usize)
        );
        assert_eq!(cutter.finish(), None);
    }

    #[test]
    fn resamples_by_averaging() {
        assert_eq!(
            resample(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], 48_000),
            vec![2.0, 5.0]
        );
        assert_eq!(resample(&[0.5; 441], 44_100).len(), 160);
        assert_eq!(resample(&[0.25; 8], RATE), vec![0.25; 8]);
    }
}
