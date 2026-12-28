use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

static OPENING: AtomicBool = AtomicBool::new(false);
static OPEN_GEN: AtomicU64 = AtomicU64::new(0);

pub struct Recorded {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

pub struct Recording {
    stop_tx: Option<Sender<()>>,
    handle: Option<JoinHandle<Result<Recorded, String>>>,
}

impl Recording {
    pub fn stop(mut self) -> Result<Recorded, String> {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        self.handle
            .take()
            .ok_or_else(|| "録音がありません".to_string())?
            .join()
            .map_err(|_| "録音が中断されました".to_string())?
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

pub fn start() -> Result<(Recording, Receiver<String>), String> {
    if OPENING.swap(true, Ordering::SeqCst) {
        return Err("マイクを準備しています".into());
    }
    let gen = OPEN_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let (ready_tx, ready_rx) = mpsc::channel();
    let (stop_tx, stop_rx) = mpsc::channel();
    let (fail_tx, fail_rx) = mpsc::channel();
    let handle = thread::spawn(move || {
        let result = record_on_audio_thread(ready_tx, stop_rx, fail_tx);
        if OPEN_GEN.load(Ordering::SeqCst) == gen {
            OPENING.store(false, Ordering::SeqCst);
        }
        result
    });
    match ready_rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(())) => Ok((
            Recording {
                stop_tx: Some(stop_tx),
                handle: Some(handle),
            },
            fail_rx,
        )),
        Ok(Err(err)) => {
            let _ = handle.join();
            Err(err)
        }
        Err(_) => {
            let _ = stop_tx.send(());
            OPEN_GEN.fetch_add(1, Ordering::SeqCst);
            OPENING.store(false, Ordering::SeqCst);
            Err("マイクの準備が時間内に終わりませんでした".into())
        }
    }
}

fn record_on_audio_thread(
    ready_tx: Sender<Result<(), String>>,
    stop_rx: Receiver<()>,
    fail_tx: Sender<String>,
) -> Result<Recorded, String> {
    let opened: Result<(Stream, Arc<Mutex<Vec<f32>>>, Arc<Mutex<Option<String>>>, u32), String> = (|| {
        let host = cpal::default_host();
        let device = host.default_input_device().ok_or_else(|| {
            "マイクが見つかりません。Windows のプライバシー設定を確認してください".to_string()
        })?;
        let supported = device
            .default_input_config()
            .map_err(|err| format!("マイクを開けません: {err}"))?;
        let sample_rate = supported.sample_rate().0;
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();
        let samples = Arc::new(Mutex::new(Vec::<f32>::new()));
        let err_message = Arc::new(Mutex::new(None::<String>));
        let stream = build_stream(
            &device,
            &config,
            sample_format,
            Arc::clone(&samples),
            Arc::clone(&err_message),
            fail_tx.clone(),
        )?;
        stream.play().map_err(|err| format!("マイクを開始できません: {err}"))?;
        Ok((stream, samples, err_message, sample_rate))
    })();
    let (stream, samples, err_message, sample_rate) = match opened {
        Ok(opened) => {
            if ready_tx.send(Ok(())).is_err() {
                return Err("マイクの準備が時間内に終わりませんでした".into());
            }
            opened
        }
        Err(err) => {
            let _ = ready_tx.send(Err(err.clone()));
            return Err(err);
        }
    };
    if stop_rx.recv_timeout(Duration::from_secs(300)).is_err() {
        let _ = fail_tx.send("録音が長すぎます".into());
        let _ = stop_rx.recv();
    }
    drop(stream);
    if let Some(err) = err_message.lock().map(|guard| guard.clone()).ok().flatten() {
        return Err(format!("マイクの録音に失敗しました: {err}"));
    }
    let samples = samples.lock().map(|guard| guard.clone()).unwrap_or_default();
    Ok(Recorded {
        samples,
        sample_rate,
    })
}

fn build_stream(
    device: &cpal::Device,
    config: &StreamConfig,
    sample_format: SampleFormat,
    samples: Arc<Mutex<Vec<f32>>>,
    err_message: Arc<Mutex<Option<String>>>,
    fail_tx: Sender<String>,
) -> Result<Stream, String> {
    let channels = config.channels as usize;
    let stream = match sample_format {
        SampleFormat::F32 => {
            let samples = Arc::clone(&samples);
            let err_message = Arc::clone(&err_message);
            let fail_tx = fail_tx.clone();
            device.build_input_stream(
                config,
                move |data: &[f32], _| push_channel(&samples, data, channels),
                move |err| remember_error(&err_message, &fail_tx, err),
                None,
            )
        }
        SampleFormat::I16 => {
            let samples = Arc::clone(&samples);
            let err_message = Arc::clone(&err_message);
            let fail_tx = fail_tx.clone();
            device.build_input_stream(
                config,
                move |data: &[i16], _| {
                    let converted: Vec<f32> = data.iter().map(|sample| *sample as f32 / 32768.0).collect();
                    push_channel(&samples, &converted, channels);
                },
                move |err| remember_error(&err_message, &fail_tx, err),
                None,
            )
        }
        SampleFormat::U16 => {
            let samples = Arc::clone(&samples);
            let err_message = Arc::clone(&err_message);
            let fail_tx = fail_tx.clone();
            device.build_input_stream(
                config,
                move |data: &[u16], _| {
                    let converted: Vec<f32> = data
                        .iter()
                        .map(|sample| (*sample as f32 - 32768.0) / 32768.0)
                        .collect();
                    push_channel(&samples, &converted, channels);
                },
                move |err| remember_error(&err_message, &fail_tx, err),
                None,
            )
        }
        _ => return Err("このマイクの録音形式には対応していません".into()),
    };
    stream.map_err(|err| format!("マイクを開けません: {err}"))
}

fn remember_error(slot: &Mutex<Option<String>>, fail_tx: &Sender<String>, err: cpal::StreamError) {
    let message = format!("マイクの録音に失敗しました: {err}");
    if let Ok(mut slot) = slot.lock() {
        *slot = Some(err.to_string());
    }
    let _ = fail_tx.send(message);
}

fn push_channel(samples: &Mutex<Vec<f32>>, data: &[f32], channels: usize) {
    let channels = channels.max(1);
    let mut guard = match samples.lock() {
        Ok(guard) => guard,
        Err(_) => return,
    };
    for frame in data.chunks(channels) {
        guard.push(frame.first().copied().unwrap_or(0.0));
    }
}

pub fn is_silent(samples: &[f32], sample_rate: u32) -> bool {
    if samples.len() < 1_000 {
        return true;
    }
    let window = (sample_rate as usize / 10).max(1);
    samples.chunks(window).all(|chunk| {
        let energy: f32 = chunk.iter().map(|sample| sample * sample).sum();
        (energy / chunk.len() as f32).sqrt() < 0.01
    })
}

pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == 0 || to == 0 || input.is_empty() || from == to {
        return input.to_vec();
    }
    let ratio = f64::from(from) / f64::from(to);
    let out_len = (input.len() as f64 / ratio) as usize;
    let mut output = Vec::with_capacity(out_len);
    for index in 0..out_len {
        let source = index as f64 * ratio;
        let left = source.floor() as usize;
        let frac = (source - left as f64) as f32;
        let a = input.get(left).copied().unwrap_or(0.0);
        let b = input.get(left + 1).copied().unwrap_or(a);
        output.push(a + (b - a) * frac);
    }
    output
}

pub fn write_wav(path: &Path, samples: &[f32], sample_rate: u32) -> Result<(), String> {
    let file = File::create(path).map_err(|err| err.to_string())?;
    let mut file = BufWriter::new(file);
    let data_len = (samples.len() * 2) as u32;
    let byte_rate = sample_rate * 2;
    file.write_all(b"RIFF").map_err(|err| err.to_string())?;
    file.write_all(&(36 + data_len).to_le_bytes()).map_err(|err| err.to_string())?;
    file.write_all(b"WAVEfmt ").map_err(|err| err.to_string())?;
    file.write_all(&16_u32.to_le_bytes()).map_err(|err| err.to_string())?;
    file.write_all(&1_u16.to_le_bytes()).map_err(|err| err.to_string())?;
    file.write_all(&1_u16.to_le_bytes()).map_err(|err| err.to_string())?;
    file.write_all(&sample_rate.to_le_bytes()).map_err(|err| err.to_string())?;
    file.write_all(&byte_rate.to_le_bytes()).map_err(|err| err.to_string())?;
    file.write_all(&2_u16.to_le_bytes()).map_err(|err| err.to_string())?;
    file.write_all(&16_u16.to_le_bytes()).map_err(|err| err.to_string())?;
    file.write_all(b"data").map_err(|err| err.to_string())?;
    file.write_all(&data_len.to_le_bytes()).map_err(|err| err.to_string())?;
    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
        file.write_all(&value.to_le_bytes()).map_err(|err| err.to_string())?;
    }
    file.flush().map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_halves_a_ramp() {
        let input = vec![0.0, 1.0, 0.0, 1.0];
        let output = resample(&input, 4, 2);
        assert_eq!(output.len(), 2);
    }

    #[test]
    fn hears_a_short_utterance_in_a_long_recording() {
        let mut samples = vec![0.0; 16_000 * 20];
        assert!(is_silent(&samples, 16_000));
        samples[16_000..19_200].fill(0.05);
        assert!(!is_silent(&samples, 16_000));
    }

    #[test]
    fn writes_a_pcm_header() {
        let path = std::env::temp_dir().join(format!("buddy-wav-{}.wav", std::process::id()));
        write_wav(&path, &[0.0, 0.5, -0.5], 16_000).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        let _ = std::fs::remove_file(path);
    }
}
