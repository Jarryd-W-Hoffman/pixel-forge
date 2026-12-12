//! A sound track for the timeline: a WAV file of the voice to lip sync
//! to. It's drawn as a waveform under the frames, played along with the
//! animation, and its loudness drives the mouth shapes.
//!
//! The track lives with the open document until it's closed; it isn't
//! saved in the .pxf (sound files are big, and they're kept anyway).

use std::sync::Arc;

use crate::app::App;
use crate::i18n::{tr, trf};

/// A loaded sound, mixed down to mono.
#[derive(Clone, Debug)]
pub struct Audio {
    pub name: String,
    /// Samples a second.
    pub rate: u32,
    /// −1 … 1.
    pub samples: Arc<Vec<f32>>,
    /// The frame the sound starts on.
    pub start_frame: usize,
}

impl Audio {
    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / self.rate.max(1) as f32
    }

    fn at(&self, s: f32) -> usize {
        ((s.max(0.0) * self.rate as f32) as usize).min(self.samples.len())
    }

    /// The loudest sample in each of `n` equal slices of `from`…`to`
    /// seconds, for drawing (0 past the end).
    pub fn peaks(&self, from: f32, to: f32, n: usize) -> Vec<f32> {
        let (a, b) = (self.at(from), self.at(to));
        (0..n)
            .map(|k| {
                let s = a + (b - a) * k / n.max(1);
                let e = (a + (b - a) * (k + 1) / n.max(1))
                    .max(s + 1)
                    .min(self.samples.len());
                self.samples
                    .get(s..e)
                    .map_or(0.0, |w| w.iter().fold(0.0f32, |m, x| m.max(x.abs())))
            })
            .collect()
    }

    /// Loudness and brightness every `step_ms`: (level 0…1 against the
    /// loud parts of the track, zero crossings per sample). The level is
    /// measured against the 95th percentile, so one pop doesn't make the
    /// rest look quiet.
    pub fn envelope(&self, step_ms: u32) -> Vec<(f32, f32)> {
        let len = (self.rate as usize * step_ms.max(1) as usize / 1000).max(1);
        let raw: Vec<(f32, f32)> = self
            .samples
            .chunks(len)
            .map(|w| {
                let rms = (w.iter().map(|x| x * x).sum::<f32>() / w.len() as f32).sqrt();
                let crossings = w
                    .windows(2)
                    .filter(|p| (p[0] >= 0.0) != (p[1] >= 0.0))
                    .count();
                (rms, crossings as f32 / w.len() as f32)
            })
            .collect();
        let mut sorted: Vec<f32> = raw.iter().map(|r| r.0).collect();
        sorted.sort_by(f32::total_cmp);
        let loud = sorted
            .get(sorted.len() * 95 / 100)
            .copied()
            .unwrap_or(0.0)
            .max(1e-4);
        raw.into_iter()
            .map(|(rms, z)| ((rms / loud).min(1.0), z))
            .collect()
    }
}

/// Read a WAV file: 8, 16, 24 or 32-bit PCM, or 32/64-bit float, any
/// number of channels (mixed to mono).
pub fn parse_wav(bytes: &[u8]) -> Result<(u32, Vec<f32>), String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(tr("not a WAV file").into());
    }
    let u16_at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
    let u32_at =
        |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    let mut fmt = None;
    let mut data = None;
    let mut i = 12;
    while i + 8 <= bytes.len() {
        let id = &bytes[i..i + 4];
        let size = u32_at(i + 4) as usize;
        let body = i + 8;
        let end = (body + size).min(bytes.len());
        if id == b"fmt " && size >= 16 {
            let mut format = u16_at(body);
            if format == 0xfffe && size >= 26 {
                format = u16_at(body + 24); // extensible: the real format
            }
            fmt = Some((
                format,
                u16_at(body + 2),
                u32_at(body + 4),
                u16_at(body + 14),
            ));
        } else if id == b"data" {
            data = Some(&bytes[body..end]);
        }
        i = body + size + (size & 1);
    }
    let (format, channels, rate, bits) =
        fmt.ok_or_else(|| tr("no format in the WAV file").to_string())?;
    let data = data.ok_or_else(|| tr("no sound in the WAV file").to_string())?;
    let channels = channels.max(1) as usize;
    let width = (bits as usize).div_ceil(8);
    let sample = |b: &[u8]| -> Option<f32> {
        Some(match (format, bits) {
            (1, 8) => (b[0] as f32 - 128.0) / 128.0,
            (1, 16) => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
            (1, 24) => (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0,
            (1, 32) => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
            (3, 32) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            (3, 64) => f64::from_le_bytes(b[..8].try_into().ok()?) as f32,
            _ => return None,
        })
    };
    let frame = width * channels;
    if frame == 0 || rate == 0 {
        return Err(tr("unsupported WAV format").into());
    }
    let mut out = Vec::with_capacity(data.len() / frame);
    for f in data.chunks_exact(frame) {
        let mut sum = 0.0;
        for c in f.chunks_exact(width) {
            sum += sample(c).ok_or_else(|| {
                trf(
                    "unsupported WAV format ({bits}-bit, type {format})",
                    &[("bits", &bits), ("format", &format)],
                )
            })?;
        }
        out.push((sum / channels as f32).clamp(-1.0, 1.0));
    }
    Ok((rate, out))
}

/// A 16-bit mono WAV file of `samples`.
pub fn encode_wav(samples: &[f32], rate: u32) -> Vec<u8> {
    let data = samples.len() as u32 * 2;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    b
}

// --- playing ----------------------------------------------------------------

/// The sound being played, if any.
#[derive(Default)]
pub struct Player {
    #[cfg(not(target_arch = "wasm32"))]
    child: Option<std::process::Child>,
    #[cfg(target_arch = "wasm32")]
    element: Option<web_sys::HtmlAudioElement>,
}

impl Player {
    pub fn stop(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(e) = self.element.take() {
            let _ = e.pause();
        }
    }

    /// Play `samples` from the start, replacing what's playing. False if
    /// there's no way to play sound here.
    pub fn play(&mut self, samples: &[f32], rate: u32) -> bool {
        self.stop();
        let wav = encode_wav(samples, rate);
        #[cfg(not(target_arch = "wasm32"))]
        {
            use std::process::{Command, Stdio};
            let path = std::env::temp_dir().join("pixel-forge-sound.wav");
            if std::fs::write(&path, wav).is_err() {
                return false;
            }
            let p = path.to_string_lossy().to_string();
            let players: Vec<(&str, Vec<String>)> = if cfg!(target_os = "macos") {
                vec![("afplay", vec![p])]
            } else if cfg!(windows) {
                let script = format!("(New-Object Media.SoundPlayer '{p}').PlaySync()");
                vec![(
                    "powershell",
                    vec!["-NoProfile".into(), "-Command".into(), script],
                )]
            } else {
                vec![
                    ("paplay", vec![p.clone()]),
                    ("pw-play", vec![p.clone()]),
                    ("aplay", vec!["-q".into(), p]),
                ]
            };
            for (cmd, args) in players {
                let child = Command::new(cmd)
                    .args(args)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();
                if let Ok(c) = child {
                    self.child = Some(c);
                    return true;
                }
            }
            false
        }
        #[cfg(target_arch = "wasm32")]
        {
            let Some(url) = blob_url(&wav) else {
                return false;
            };
            let Ok(e) = web_sys::HtmlAudioElement::new_with_src(&url) else {
                return false;
            };
            let _ = e.play();
            self.element = Some(e);
            true
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn blob_url(bytes: &[u8]) -> Option<String> {
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::of1(&array);
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type("audio/wav");
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &opts).ok()?;
    web_sys::Url::create_object_url_with_blob(&blob).ok()
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
    }
}

// --- the app ------------------------------------------------------------------

impl App {
    /// Seconds from the sound's start to the start of `frame` (negative
    /// before it).
    pub fn audio_time(&self, frame: usize) -> f32 {
        let Some(a) = &self.audio else { return 0.0 };
        let ms = |r: std::ops::Range<usize>| -> f32 {
            r.map(|f| self.doc.frames.get(f).map_or(0, |f| f.delay_ms) as f32)
                .sum::<f32>()
        };
        if frame >= a.start_frame {
            ms(a.start_frame..frame) / 1000.0
        } else {
            -ms(frame..a.start_frame) / 1000.0
        }
    }

    pub fn import_audio_bytes(&mut self, name: &str, bytes: &[u8]) {
        match parse_wav(bytes) {
            Ok((rate, samples)) => {
                self.audio = Some(Audio {
                    name: name.to_string(),
                    rate,
                    samples: Arc::new(samples),
                    start_frame: self.frame,
                });
                let secs = self.audio.as_ref().map_or(0.0, Audio::seconds);
                self.notify(trf(
                    "{name}: {s} s of sound, starting on frame {n}",
                    &[
                        ("name", &name),
                        ("s", &format!("{secs:.1}")),
                        ("n", &(self.frame + 1)),
                    ],
                ));
            }
            Err(e) => self.notify(trf(
                "Couldn't read {name}: {error}",
                &[("name", &name), ("error", &e)],
            )),
        }
    }

    /// Ask for a WAV file to put under the timeline.
    pub fn import_audio(&mut self) {
        if crate::platform::WEB {
            return crate::platform::pick(crate::platform::Purpose::Audio, "WAV sound", &["wav"]);
        }
        let Some(path) = crate::platform::FileDialog::new()
            .add_filter("WAV sound", &["wav"])
            .pick_file()
        else {
            return;
        };
        self.import_audio_path(&path);
    }

    pub fn import_audio_path(&mut self, path: &std::path::Path) {
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        match std::fs::read(path) {
            Ok(bytes) => self.import_audio_bytes(&name, &bytes),
            Err(e) => self.notify(trf(
                "Couldn't read {name}: {error}",
                &[("name", &name), ("error", &e)],
            )),
        }
    }

    /// Height of the timeline's sound row (0 without a sound).
    pub fn sound_row(&self) -> f32 {
        if self.audio.is_some() {
            30.0
        } else {
            0.0
        }
    }

    /// Move the sound to start on the current frame.
    pub fn audio_start_here(&mut self) {
        let f = self.frame;
        if let Some(a) = &mut self.audio {
            a.start_frame = f;
        }
    }

    pub fn clear_audio(&mut self) {
        self.player.stop();
        self.audio = None;
    }

    /// Start the sound to match the frame now showing, if it's over the
    /// sound (or stop it).
    pub fn sync_sound(&mut self) {
        let Some(a) = &self.audio else { return };
        let t = self.audio_time(self.frame);
        if !self.playback.playing || t < 0.0 || t >= a.seconds() {
            return self.player.stop();
        }
        let from = (t * a.rate as f32) as usize;
        let (samples, rate) = (a.samples.clone(), a.rate);
        if !self.player.play(&samples[from..], rate) && !self.sound_warned {
            self.sound_warned = true;
            self.notify(tr(
                "No sound player found: install paplay, pw-play or aplay to hear the track",
            ));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::document::Document;

    /// A tone that's on for `on` seconds, off for `off`, `n` times.
    pub(crate) fn bursts(rate: u32, on: f32, off: f32, n: usize) -> Vec<f32> {
        let mut s = Vec::new();
        for _ in 0..n {
            let k = (on * rate as f32) as usize;
            s.extend((0..k).map(|i| (i as f32 * 0.05).sin() * 0.6));
            s.extend(std::iter::repeat_n(0.0, (off * rate as f32) as usize));
        }
        s
    }

    #[test]
    fn wav_round_trips_and_formats_mix_to_mono() {
        let s = bursts(8000, 0.1, 0.1, 2);
        let (rate, back) = parse_wav(&encode_wav(&s, 8000)).unwrap();
        assert_eq!(rate, 8000);
        assert_eq!(back.len(), s.len());
        assert!(back.iter().zip(&s).all(|(a, b)| (a - b).abs() < 1e-3));
        // 8-bit stereo: left full up, right silent → half up
        let mut b = encode_wav(&[0.0], 8000);
        b[22] = 2; // channels
        b[34] = 8; // bits
        let n = b.len();
        b[n - 2] = 255;
        b[n - 1] = 128;
        let (_, mono) = parse_wav(&b).unwrap();
        assert_eq!(mono.len(), 1);
        assert!((mono[0] - 0.496).abs() < 0.01, "{}", mono[0]);
        assert!(parse_wav(b"RIFF....AVI ").is_err());
    }

    #[test]
    fn envelope_finds_the_loud_parts() {
        let a = Audio {
            name: "x".into(),
            rate: 8000,
            samples: Arc::new(bursts(8000, 0.2, 0.2, 3)),
            start_frame: 0,
        };
        let env = a.envelope(100);
        let loud: Vec<bool> = env.iter().map(|e| e.0 > 0.5).collect();
        assert_eq!(loud, [true, true, false, false].repeat(3));
        let p = a.peaks(0.0, 0.4, 4);
        assert!(p[0] > 0.5 && p[3] == 0.0);
    }

    #[test]
    fn frame_times_count_from_the_start_frame() {
        let mut app = App::with_document(Document::new(4, 4));
        for _ in 0..3 {
            app.add_frame();
        }
        app.set_frame(1);
        app.import_audio_bytes("v.wav", &encode_wav(&[0.0; 800], 8000));
        let d = app.doc.frames[0].delay_ms as f32 / 1000.0;
        assert_eq!(app.audio.as_ref().unwrap().start_frame, 1);
        assert_eq!(app.audio_time(1), 0.0);
        assert!((app.audio_time(3) - 2.0 * d).abs() < 1e-6);
        assert!((app.audio_time(0) + d).abs() < 1e-6);
    }
}
