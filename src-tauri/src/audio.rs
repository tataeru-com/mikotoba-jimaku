/// Mixes interleaved frames to mono and lowers the rate to 16 kHz by
/// averaging the input samples behind each output sample.
pub struct Downsampler {
    from: u32,
    acc: u32,
    sum: f32,
    n: u32,
}

pub const RATE: u32 = 16_000;

impl Downsampler {
    pub fn new(from: u32) -> Result<Self, String> {
        if from < RATE {
            return Err(format!("マイクのサンプリング周波数 {from} Hz が低すぎます（{RATE} Hz 以上が必要です）"));
        }
        Ok(Self { from, acc: 0, sum: 0.0, n: 0 })
    }

    // ponytail: a box filter, not a proper low-pass; swap in a windowed-sinc
    // resampler if sibilants come out wrong on some microphones.
    pub fn push(&mut self, interleaved: &[f32], channels: usize) -> Vec<f32> {
        let mut out = Vec::with_capacity(interleaved.len() * RATE as usize / self.from as usize + 1);
        for frame in interleaved.chunks_exact(channels) {
            self.sum += frame.iter().sum::<f32>() / channels as f32;
            self.n += 1;
            self.acc += RATE;
            if self.acc >= self.from {
                self.acc -= self.from;
                out.push(self.sum / self.n as f32);
                self.sum = 0.0;
                self.n = 0;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_48k_becomes_a_third_as_many_mono_samples() {
        let mut d = Downsampler::new(48_000).unwrap();
        let stereo: Vec<f32> = [0.25, 0.75].repeat(4_800);
        let out = d.push(&stereo, 2);
        assert_eq!(out.len(), 1_600);
        assert!(out.iter().all(|&s| (s - 0.5).abs() < 1e-6));
    }

    #[test]
    fn one_second_at_44_1k_is_one_second_at_16k_across_pieces() {
        let mut d = Downsampler::new(44_100).unwrap();
        let piece = vec![0.1f32; 441];
        let total: usize = (0..100).map(|_| d.push(&piece, 1).len()).sum();
        assert_eq!(total, 16_000);
    }

    #[test]
    fn a_rate_below_16k_is_refused() {
        assert!(Downsampler::new(8_000).is_err());
    }
}

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};

/// The default microphone, handing 16 kHz mono pieces to `on_audio` on the
/// audio thread until dropped.
pub struct Microphone(#[allow(dead_code)] cpal::Stream);

impl Microphone {
    pub fn start(on_audio: impl FnMut(Vec<f32>) + Send + 'static) -> Result<Self, String> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or("マイクが見つかりません。Windows の「設定」→「サウンド」で入力デバイスを確認してください。")?;
        let config = device.default_input_config().map_err(|e| format!("マイクの設定を読めません: {e}"))?;
        let down = Downsampler::new(config.sample_rate())?;
        let channels = config.channels() as usize;
        let format = config.sample_format();
        let config = config.config();
        let stream = match format {
            cpal::SampleFormat::F32 => open::<f32>(&device, config, channels, down, on_audio),
            cpal::SampleFormat::I16 => open::<i16>(&device, config, channels, down, on_audio),
            cpal::SampleFormat::I32 => open::<i32>(&device, config, channels, down, on_audio),
            other => Err(format!("このマイクの形式 {other} には対応していません")),
        }?;
        stream.play().map_err(|e| format!("マイクを開けませんでした: {e}"))?;
        Ok(Self(stream))
    }
}

fn open<T: SizedSample>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    channels: usize,
    mut down: Downsampler,
    mut on_audio: impl FnMut(Vec<f32>) + Send + 'static,
) -> Result<cpal::Stream, String>
where
    f32: FromSample<T>,
{
    let mut buf = Vec::new();
    device
        .build_input_stream::<T, _, _>(
            config,
            move |data: &[T], _| {
                buf.clear();
                buf.extend(data.iter().map(|&s| f32::from_sample_(s)));
                on_audio(down.push(&buf, channels));
            },
            |e| eprintln!("マイクのエラー: {e}"),
            None,
        )
        .map_err(|e| format!("マイクを開けませんでした: {e}"))
}

/// The samples of a 16-bit PCM WAV file, at 16 kHz mono.
pub fn read_wav(path: &str) -> Result<Vec<f32>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let (mut channels, mut rate, mut pos) = (0usize, 0u32, 12usize);
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let len = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = &bytes[pos + 8..(pos + 8 + len).min(bytes.len())];
        match id {
            b"fmt " if body.len() >= 16 => {
                if u16::from_le_bytes([body[14], body[15]]) != 16 {
                    return Err(format!("{path}: 16 ビット PCM の WAV にしてください"));
                }
                channels = u16::from_le_bytes([body[2], body[3]]) as usize;
                rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
            }
            b"data" if channels > 0 => {
                let pcm: Vec<f32> = body
                    .chunks_exact(2)
                    .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0)
                    .collect();
                return Ok(Downsampler::new(rate)?.push(&pcm, channels));
            }
            _ => {}
        }
        pos += 8 + len + (len & 1);
    }
    Err(format!("{path}: WAV として読めません"))
}
