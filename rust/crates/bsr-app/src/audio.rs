//! Playing the built-in voices through the default sound output:
//! ALSA on Linux, AAudio on Android (via cpal). Blocking: run it on a blocking thread.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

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

/// A piece of sound for [`play_stream`]: mono `samples` at `rate` Hz. `on_start` runs when the
/// device starts playing it (to time word highlighting).
pub struct Chunk {
    pub samples: Vec<f32>,
    pub rate: u32,
    pub on_start: Option<Box<dyn FnOnce() + Send>>,
}

/// Play chunks in order as they arrive, until the sender is dropped and everything has been
/// heard, or `cancel` is set. If the next chunk is late, the device plays silence meanwhile.
pub fn play_stream(rx: std::sync::mpsc::Receiver<Chunk>, cancel: &AtomicBool) -> Result<(), String> {
    // Don't open the device until there is something to play (a voice may take a while to load).
    let first = loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(c) => break c,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
        }
    };
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("No sound output found.")?;
    let supported = device.default_output_config().map_err(|e| format!("Sound output: {e}"))?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    match format {
        SampleFormat::F32 => run::<f32>(&device, config, first, rx, cancel),
        SampleFormat::I16 => run::<i16>(&device, config, first, rx, cancel),
        SampleFormat::I32 => run::<i32>(&device, config, first, rx, cancel),
        SampleFormat::U16 => run::<u16>(&device, config, first, rx, cancel),
        SampleFormat::F64 => run::<f64>(&device, config, first, rx, cancel),
        other => Err(format!("Unsupported sound format {other}.")),
    }
}

fn run<T>(
    device: &cpal::Device,
    config: StreamConfig,
    first: Chunk,
    rx: std::sync::mpsc::Receiver<Chunk>,
    cancel: &AtomicBool,
) -> Result<(), String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let rate = config.sample_rate;
    let pos = Arc::new(AtomicUsize::new(0));
    let failed = Arc::new(AtomicBool::new(false));
    let data: Arc<std::sync::Mutex<Vec<f32>>> = Arc::default();
    // Where each chunk starts (in device samples), and what to run when it does.
    let mut markers: Vec<(usize, Box<dyn FnOnce() + Send>)> = Vec::new();
    let add = |c: Chunk, markers: &mut Vec<(usize, Box<dyn FnOnce() + Send>)>| {
        let out = resample(&c.samples, c.rate, rate);
        let mut d = data.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(f) = c.on_start {
            markers.push((d.len(), f));
        }
        d.extend_from_slice(&out);
    };
    add(first, &mut markers);
    let (p, d, f) = (pos.clone(), data.clone(), failed.clone());
    let stream = device
        .build_output_stream(
            config,
            move |buf: &mut [T], _: &cpal::OutputCallbackInfo| {
                let mut i = p.load(Ordering::Relaxed);
                // Never wait in the audio callback: if the data is being extended, play silence.
                let guard = d.try_lock().ok();
                let have = guard.as_ref().map_or(0, |g| g.len());
                for frame in buf.chunks_mut(channels) {
                    // Past the end (the next chunk isn't ready yet): silence, and wait there.
                    let v = if i < have { let v = guard.as_ref().unwrap()[i]; i += 1; v } else { 0.0 };
                    for s in frame.iter_mut() {
                        *s = T::from_sample(v);
                    }
                }
                p.store(i, Ordering::Relaxed);
            },
            move |e: cpal::Error| {
                // An underrun (e.g. while the CPU is busy making the next sentence) is survivable;
                // a lost device isn't. Real stalls are caught by the loop below either way.
                use cpal::ErrorKind as K;
                if matches!(e.kind(), K::DeviceNotAvailable | K::HostUnavailable | K::StreamInvalidated | K::PermissionDenied) {
                    f.store(true, Ordering::Relaxed);
                }
            },
            None,
        )
        .map_err(|e| format!("Couldn't open the sound output: {e}"))?;
    stream.play().map_err(|e| format!("Couldn't start the sound output: {e}"))?;
    let mut done = false;
    let mut last = (0usize, std::time::Instant::now());
    loop {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        loop {
            match rx.try_recv() {
                Ok(c) => add(c, &mut markers),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if !done {
                        // Everything has arrived: a short tail so the device buffer empties.
                        data.lock().unwrap_or_else(|e| e.into_inner()).extend(std::iter::repeat_n(0.0, rate as usize / 5));
                        done = true;
                    }
                    break;
                }
            }
        }
        let now = pos.load(Ordering::Relaxed);
        while markers.first().is_some_and(|(at, _)| *at <= now) {
            (markers.remove(0).1)();
        }
        let len = data.lock().unwrap_or_else(|e| e.into_inner()).len();
        if done && now >= len {
            break;
        }
        // Device lost or stalled (it should always be consuming, even silence): don't hang.
        if now != last.0 || now >= len {
            last = (now, std::time::Instant::now());
        }
        if failed.load(Ordering::Relaxed) || last.1.elapsed() > Duration::from_secs(5) {
            return Err("The sound output stopped.".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    drop(stream);
    Ok(())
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
        let started = Arc::new(AtomicUsize::new(0));
        let s2 = started.clone();
        tx.send(Chunk { samples: tone(440.0), rate: 24000, on_start: Some(Box::new(move || { s2.fetch_add(1, Ordering::Relaxed); })) }).unwrap();
        let s3 = started.clone();
        let late = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            tx.send(Chunk { samples: tone(660.0), rate: 24000, on_start: Some(Box::new(move || { s3.fetch_add(1, Ordering::Relaxed); })) }).unwrap();
        });
        let t0 = std::time::Instant::now();
        play_stream(rx, &AtomicBool::new(false)).unwrap();
        late.join().unwrap();
        assert_eq!(started.load(Ordering::Relaxed), 2);
        assert!(t0.elapsed() > Duration::from_millis(1900), "{:?}", t0.elapsed());
    }
}
