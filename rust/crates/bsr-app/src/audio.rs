//! Playing the built-in voices through the default sound output:
//! ALSA on Linux, AAudio on Android (via cpal). The output stays open while listening, so
//! verses follow one another without reopening it.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};

/// Linear resampling (plenty for speech).
pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let n = ((input.len() as f64) / ratio).floor() as usize;
    (0..n)
        .map(|i| {
            let pos = i as f64 * ratio;
            let k = pos as usize;
            let frac = (pos - k as f64) as f32;
            let a = input[k];
            let b = *input.get(k + 1).unwrap_or(&a);
            a + (b - a) * frac
        })
        .collect()
}

/// A piece of sound for [`Output::play`]: mono `samples` at `rate` Hz. `on_start` runs when the
/// device starts playing it (to time word highlighting).
pub struct Chunk {
    pub samples: Vec<f32>,
    pub rate: u32,
    pub on_start: Option<Box<dyn FnOnce() + Send>>,
}

/// How long the sound output stays open with nothing to play (between verses it just plays
/// silence, so there's no reopening delay and no click).
const IDLE_CLOSE: Duration = Duration::from_secs(30);

/// The sound output, kept open across verses while listening.
#[derive(Default)]
pub struct Output {
    dev: Mutex<Option<Device>>,
}

/// What the device's own thread and its callback share.
struct Shared {
    /// Blocks of an older generation are dropped unheard (a stop, or a new verse).
    round: AtomicU64,
    /// Where playback is: the sample number (counted over everything sent) just played.
    played: AtomicU64,
    /// Counts callbacks, to notice a device that stopped asking for sound.
    ticks: AtomicU64,
    /// Samples of silence played because nothing was ready (waits heard while listening).
    starved: AtomicU64,
    failed: AtomicBool,
    alive: AtomicBool,
    busy: AtomicBool,
    /// When the last verse finished (ms since `born`).
    idle_since: AtomicU64,
    born: Instant,
}

struct Block {
    round: u64,
    start: u64,
    samples: Vec<f32>,
}

struct Device {
    tx: Sender<Block>,
    shared: Arc<Shared>,
    rate: u32,
    /// The sample number after the last block sent.
    end: u64,
    /// Dropped to close the device.
    _close: Sender<()>,
}

impl Output {
    /// Play chunks in order as they arrive, until the sender is dropped and everything has been
    /// heard, or `cancel` is set (then it stops at once). If the next chunk is late, the device
    /// plays silence meanwhile. Blocking: run it on a blocking thread.
    pub fn play(&self, rx: Receiver<Chunk>, cancel: &AtomicBool) -> Result<(), String> {
        // Don't open the device until there is something to play (a voice may take a while to load).
        let first = loop {
            if cancel.load(Ordering::Relaxed) {
                return Ok(());
            }
            match rx.recv_timeout(Duration::from_millis(20)) {
                Ok(c) => break c,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        };
        // One verse at a time: a stopped one lets go within 10 ms.
        let mut guard = self.dev.lock().unwrap_or_else(|e| e.into_inner());
        if guard.as_ref().is_none_or(|d| !d.shared.alive.load(Ordering::Relaxed) || d.shared.failed.load(Ordering::Relaxed)) {
            *guard = None;
            *guard = Some(Device::open()?);
        }
        let dev = guard.as_mut().unwrap();
        let sh = dev.shared.clone();
        sh.busy.store(true, Ordering::Relaxed);
        let result = dev.feed(first, rx, cancel);
        sh.idle_since.store(sh.born.elapsed().as_millis() as u64, Ordering::Relaxed);
        sh.busy.store(false, Ordering::Relaxed);
        if result.is_err() {
            *guard = None;
        }
        result
    }
}

impl Output {
    /// Seconds of silence heard so far because the voice wasn't ready (since the output opened).
    #[cfg(test)]
    pub fn waited(&self) -> f32 {
        let g = self.dev.lock().unwrap();
        g.as_ref().map_or(0.0, |d| d.shared.starved.load(Ordering::Relaxed) as f32 / d.rate as f32)
    }
}

impl Device {
    /// Open the default output on its own thread (a stream must stay on the thread that made it).
    fn open() -> Result<Device, String> {
        let (tx, rx) = mpsc::channel::<Block>();
        let (close_tx, close_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, String>>();
        let shared = Arc::new(Shared {
            round: AtomicU64::new(0),
            played: AtomicU64::new(0),
            ticks: AtomicU64::new(0),
            starved: AtomicU64::new(0),
            failed: AtomicBool::new(false),
            alive: AtomicBool::new(true),
            busy: AtomicBool::new(true),
            idle_since: AtomicU64::new(0),
            born: Instant::now(),
        });
        let sh = shared.clone();
        // Measurements (debug builds): a silent device that plays in real time.
        #[cfg(debug_assertions)]
        if std::env::var_os("BSR_NULL_AUDIO").is_some() {
            let mut fill = filler(rx, sh.clone());
            std::thread::spawn(move || {
                while close_rx.try_recv() == Err(TryRecvError::Empty) {
                    std::thread::sleep(Duration::from_millis(10));
                    (0..480).for_each(|_| {
                        fill();
                    });
                    sh.ticks.fetch_add(1, Ordering::Relaxed);
                }
                sh.alive.store(false, Ordering::Relaxed);
            });
            return Ok(Device { tx, shared, rate: 48_000, end: 0, _close: close_tx });
        }
        std::thread::spawn(move || {
            let stream = match build(rx, sh.clone()) {
                Ok((stream, rate)) => {
                    let _ = ready_tx.send(Ok(rate));
                    stream
                }
                Err(e) => {
                    sh.alive.store(false, Ordering::Relaxed);
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            // Until closed, or left unused for a while, or lost.
            loop {
                match close_rx.recv_timeout(Duration::from_millis(500)) {
                    Err(RecvTimeoutError::Timeout) => {}
                    _ => break,
                }
                let idle = sh.born.elapsed().as_millis() as u64 - sh.idle_since.load(Ordering::Relaxed);
                if sh.failed.load(Ordering::Relaxed) || (!sh.busy.load(Ordering::Relaxed) && idle > IDLE_CLOSE.as_millis() as u64) {
                    break;
                }
            }
            sh.alive.store(false, Ordering::Relaxed);
            drop(stream);
        });
        let rate = ready_rx.recv().map_err(|_| "The sound output didn't start.".to_string())??;
        Ok(Device { tx, shared, rate, end: 0, _close: close_tx })
    }

    fn feed(&mut self, first: Chunk, rx: Receiver<Chunk>, cancel: &AtomicBool) -> Result<(), String> {
        let sh = self.shared.clone();
        // A new generation: anything left from an earlier verse is dropped.
        let round = sh.round.fetch_add(1, Ordering::AcqRel) + 1;
        let mut markers: Vec<(u64, Box<dyn FnOnce() + Send>)> = Vec::new();
        let add = |c: Chunk, dev: &mut Device, markers: &mut Vec<(u64, Box<dyn FnOnce() + Send>)>| {
            let samples = resample(&c.samples, c.rate, dev.rate);
            let start = dev.end;
            dev.end += samples.len() as u64;
            if let Some(f) = c.on_start {
                markers.push((start, f));
            }
            let _ = dev.tx.send(Block { round, start, samples });
        };
        add(first, self, &mut markers);
        let mut done = false;
        let mut last = (sh.ticks.load(Ordering::Relaxed), Instant::now());
        loop {
            if cancel.load(Ordering::Relaxed) {
                // Silence at once (unless a newer verse has already taken over).
                let _ = sh.round.compare_exchange(round, round + 1, Ordering::AcqRel, Ordering::Relaxed);
                return Ok(());
            }
            while !done {
                match rx.try_recv() {
                    Ok(c) => add(c, self, &mut markers),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => done = true,
                }
            }
            let now = sh.played.load(Ordering::Acquire);
            while markers.first().is_some_and(|(at, _)| *at <= now) {
                (markers.remove(0).1)();
            }
            if done && now >= self.end {
                return Ok(());
            }
            // The device should always be asking for sound, even silence: if it stops, don't hang.
            let ticks = sh.ticks.load(Ordering::Relaxed);
            if ticks != last.0 {
                last = (ticks, Instant::now());
            }
            if sh.failed.load(Ordering::Relaxed) || !sh.alive.load(Ordering::Relaxed) || last.1.elapsed() > Duration::from_secs(5) {
                return Err("The sound output stopped.".into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn build(rx: Receiver<Block>, sh: Arc<Shared>) -> Result<(cpal::Stream, u32), String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("No sound output found.")?;
    let supported = device.default_output_config().map_err(|e| format!("Sound output: {e}"))?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let rate = config.sample_rate;
    let stream = match format {
        SampleFormat::F32 => stream::<f32>(&device, config, rx, sh),
        SampleFormat::I16 => stream::<i16>(&device, config, rx, sh),
        SampleFormat::I32 => stream::<i32>(&device, config, rx, sh),
        SampleFormat::U16 => stream::<u16>(&device, config, rx, sh),
        SampleFormat::F64 => stream::<f64>(&device, config, rx, sh),
        other => return Err(format!("Unsupported sound format {other}.")),
    }?;
    stream.play().map_err(|e| format!("Couldn't start the sound output: {e}"))?;
    Ok((stream, rate))
}

fn stream<T>(device: &cpal::Device, config: StreamConfig, rx: Receiver<Block>, sh: Arc<Shared>) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let mut fill = filler(rx, sh.clone());
    let f = sh.clone();
    device
        .build_output_stream(
            config,
            move |buf: &mut [T], _: &cpal::OutputCallbackInfo| {
                for frame in buf.chunks_mut(channels) {
                    let v = fill();
                    for s in frame.iter_mut() {
                        *s = T::from_sample(v);
                    }
                }
                sh.ticks.fetch_add(1, Ordering::Relaxed);
            },
            move |e: cpal::Error| {
                // An underrun (e.g. while the CPU is busy making the next sentence) is survivable;
                // a lost device isn't. Real stalls are caught by `feed` either way.
                use cpal::ErrorKind as K;
                if matches!(e.kind(), K::DeviceNotAvailable | K::HostUnavailable | K::StreamInvalidated | K::PermissionDenied) {
                    f.failed.store(true, Ordering::Relaxed);
                }
            },
            None,
        )
        .map_err(|e| format!("Couldn't open the sound output: {e}"))
}

/// The next sample for the device: from the current generation's blocks in order, or silence
/// when there's none yet. Never waits (it runs in the audio callback).
fn filler(rx: Receiver<Block>, sh: Arc<Shared>) -> impl FnMut() -> f32 + Send {
    let mut cur: Option<(Block, usize)> = None;
    move || {
        let round = sh.round.load(Ordering::Acquire);
        loop {
            if let Some((b, i)) = &mut cur {
                if b.round == round && *i < b.samples.len() {
                    let v = b.samples[*i];
                    *i += 1;
                    sh.played.store(b.start + *i as u64, Ordering::Release);
                    return v;
                }
            }
            cur = None;
            match rx.try_recv() {
                Ok(b) if b.round == round => cur = Some((b, 0)),
                Ok(_) => continue, // stopped: dropped unheard
                Err(_) => {
                    sh.starved.fetch_add(1, Ordering::Relaxed);
                    return 0.0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampling() {
        let x: Vec<f32> = (0..22050).map(|i| (i as f32 / 10.0).sin()).collect();
        assert_eq!(resample(&x, 22050, 48000).len(), 48000);
        assert_eq!(resample(&x, 22050, 22050).len(), 22050);
        assert!(resample(&[], 22050, 48000).is_empty());
    }

    fn shared() -> Arc<Shared> {
        Arc::new(Shared {
            round: AtomicU64::new(1),
            played: AtomicU64::new(0),
            ticks: AtomicU64::new(0),
            starved: AtomicU64::new(0),
            failed: AtomicBool::new(false),
            alive: AtomicBool::new(true),
            busy: AtomicBool::new(false),
            idle_since: AtomicU64::new(0),
            born: Instant::now(),
        })
    }

    #[test]
    fn blocks_play_in_order_then_silence() {
        let (tx, rx) = mpsc::channel();
        let sh = shared();
        let mut fill = filler(rx, sh.clone());
        assert_eq!(fill(), 0.0, "nothing yet: silence");
        tx.send(Block { round: 1, start: 0, samples: vec![0.1, 0.2] }).unwrap();
        tx.send(Block { round: 1, start: 2, samples: vec![0.3] }).unwrap();
        assert_eq!([fill(), fill(), fill(), fill()], [0.1, 0.2, 0.3, 0.0]);
        assert_eq!(sh.played.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn a_new_generation_drops_what_is_left() {
        let (tx, rx) = mpsc::channel();
        let sh = shared();
        let mut fill = filler(rx, sh.clone());
        tx.send(Block { round: 1, start: 0, samples: vec![0.1, 0.2, 0.3] }).unwrap();
        tx.send(Block { round: 1, start: 3, samples: vec![0.4] }).unwrap();
        assert_eq!(fill(), 0.1);
        sh.round.store(2, Ordering::Relaxed); // stopped
        assert_eq!(fill(), 0.0);
        tx.send(Block { round: 2, start: 4, samples: vec![0.5] }).unwrap();
        assert_eq!([fill(), fill()], [0.5, 0.0]);
        assert_eq!(sh.played.load(Ordering::Relaxed), 5);
    }
}

#[cfg(test)]
mod stream_tests {
    use super::*;

    /// Plays two quiet beeps with a gap while the second is "being made". `-- --ignored`
    #[test]
    #[ignore]
    fn streams_chunks_with_a_late_one() {
        let tone = |hz: f32| -> Vec<f32> { (0..12000).map(|i| (i as f32 * hz * std::f32::consts::TAU / 24000.0).sin() * 0.05).collect() };
        let (tx, rx) = std::sync::mpsc::channel();
        let started = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let s2 = started.clone();
        tx.send(Chunk { samples: tone(440.0), rate: 24000, on_start: Some(Box::new(move || { s2.fetch_add(1, Ordering::Relaxed); })) }).unwrap();
        let s3 = started.clone();
        let late = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            tx.send(Chunk { samples: tone(660.0), rate: 24000, on_start: Some(Box::new(move || { s3.fetch_add(1, Ordering::Relaxed); })) }).unwrap();
        });
        let t0 = std::time::Instant::now();
        Output::default().play(rx, &AtomicBool::new(false)).unwrap();
        late.join().unwrap();
        assert_eq!(started.load(Ordering::Relaxed), 2);
        assert!(t0.elapsed() > Duration::from_millis(1900), "{:?}", t0.elapsed());
    }
}
