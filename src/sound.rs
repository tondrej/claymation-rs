//! Short sounds for games, made from sine waves and noise, so there are no sound files.

use crate::scene::Scene;
use crate::sdf::hash3;
use std::f64::consts::TAU;
use std::sync::Arc;

/// Samples a second.
const RATE: u32 = 48_000;

/// A sound, worked out in advance. Make it while building the scene and play it with [`Scene::play`].
#[derive(Clone, Debug)]
pub struct Sound(Arc<[f32]>);

impl Sound {
    fn make(seconds: f64, volume: f64, mut wave: impl FnMut(usize, f64) -> f64) -> Self {
        let n = (seconds * RATE as f64).ceil().max(1.0);
        // It dies away to a thousandth, evenly to the ear, with a breath at the start so that it does not click.
        let loud = |i: f64| volume * (0.001 / volume.max(0.002)).powf(i / n) * (i / 48.0).min(1.0);
        Sound((0..n as usize).map(|i| (wave(i, i as f64 / n) * loud(i as f64)) as f32).collect())
    }
    /// A soft note that slides from one pitch to another, in hertz, and dies away. A volume of 0.2 is plenty.
    pub fn tone(from: f64, to: f64, seconds: f64, volume: f64) -> Self {
        let mut turn = 0.0;
        Self::make(seconds, volume, |_, p| {
            turn += from * (to / from).powf(p) / RATE as f64;
            (turn * TAU).sin()
        })
    }
    /// A hiss that keeps only the pitches near one that slides, in hertz: water, sand, a breath.
    pub fn hiss(from: f64, to: f64, seconds: f64, volume: f64) -> Self {
        Self::noise(from, to, seconds, volume, false)
    }
    /// Noise with everything above a sliding pitch taken off: a thud, a step.
    pub fn rumble(from: f64, to: f64, seconds: f64, volume: f64) -> Self {
        Self::noise(from, to, seconds, volume, true)
    }
    fn noise(from: f64, to: f64, seconds: f64, volume: f64, low: bool) -> Self {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        Self::make(seconds, volume, |i, p| {
            let (sn, cs) = (TAU * from * (to / from).powf(p) / RATE as f64).sin_cos();
            let a = sn / if low { 2.244 } else { 2.0 };
            let (b0, b1, b2) = if low { ((1.0 - cs) / 2.0, 1.0 - cs, (1.0 - cs) / 2.0) } else { (a, 0.0, -a) };
            let x = hash3(i as i64, 0, 0, 5) * 2.0 - 1.0;
            let y = (b0 * x + b1 * x1 + b2 * x2 + 2.0 * cs * y1 - (1.0 - a) * y2) / (1.0 + a);
            (x2, x1, y2, y1) = (x1, x, y1, y);
            y
        })
    }
    /// Another sound on top of this one, beginning so many seconds in.
    pub fn and(self, after: f64, other: Sound) -> Self {
        let skip = (after * RATE as f64) as usize;
        let mut all = self.0.to_vec();
        all.resize(all.len().max(skip + other.0.len()), 0.0);
        all[skip..].iter_mut().zip(other.0.iter()).for_each(|(a, b)| *a += b);
        Sound(all.into())
    }
    pub fn seconds(&self) -> f64 {
        self.0.len() as f64 / RATE as f64
    }
    /// The samples, for a sound of your own making or to look at one: 48000 a second, each -1 to 1.
    pub fn samples(&self) -> &[f32] {
        &self.0
    }
    pub fn from_samples(all: Vec<f32>) -> Self {
        Sound(all.into())
    }
}

impl Scene {
    /// Play a sound now, over any that are still going. Silent while a film is being made, and on a computer that has
    /// nothing to play it on. A browser allows no sound before the first key or click.
    pub fn play(&mut self, sound: &Sound) {
        if self.input.live {
            self.speaker.play(sound);
        }
    }
}

/// What the sounds come out of, opened for the first of them.
#[derive(Default)]
pub(crate) struct Speaker(Option<out::Out>, bool);
impl Speaker {
    fn play(&mut self, sound: &Sound) {
        if !std::mem::replace(&mut self.1, true) {
            self.0 = out::Out::open();
        }
        if let Some(o) = &self.0 {
            o.play(sound);
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod out {
    use super::{RATE, Sound};
    use web_sys::{AudioContext, AudioContextState};
    pub struct Out(AudioContext);
    impl Out {
        pub fn open() -> Option<Self> {
            AudioContext::new().ok().map(Out)
        }
        pub fn play(&self, s: &Sound) {
            let go = || {
                if self.0.state() != AudioContextState::Running {
                    let _ = self.0.resume()?;
                }
                let buffer = self.0.create_buffer(1, s.0.len() as u32, RATE as f32)?;
                buffer.copy_to_channel(&s.0, 0)?;
                let source = self.0.create_buffer_source()?;
                source.set_buffer(Some(&buffer));
                source.connect_with_audio_node(&self.0.destination())?;
                source.start()
            };
            let _ = go(); // no sound is no reason to stop
        }
    }
}

#[cfg(any(windows, target_os = "macos"))]
mod out {
    use super::{RATE, Sound};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::sync::{Arc, Mutex};
    /// What is sounding, and how far each has got, in samples.
    type Playing = Arc<Mutex<Vec<(Sound, f64)>>>;
    pub struct Out {
        playing: Playing,
        _stream: cpal::Stream,
    }
    impl Out {
        pub fn open() -> Option<Self> {
            let device = cpal::default_host().default_output_device()?;
            let config = device.default_output_config().ok().filter(|c| c.sample_format() == cpal::SampleFormat::F32)?.config();
            let (channels, step) = (config.channels as usize, RATE as f64 / config.sample_rate as f64);
            let playing = Playing::default();
            let theirs = playing.clone();
            let fill = move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let Ok(mut all) = theirs.lock() else { return };
                for frame in out.chunks_mut(channels) {
                    let sum: f32 = all.iter_mut().map(|(s, at)| { let v = s.0.get(*at as usize).copied().unwrap_or(0.0); *at += step; v }).sum();
                    frame.fill(sum.clamp(-1.0, 1.0));
                }
                all.retain(|(s, at)| (*at as usize) < s.0.len());
            };
            let stream = device.build_output_stream(config, fill, |_| {}, None).ok()?;
            stream.play().ok()?;
            Some(Out { playing, _stream: stream })
        }
        pub fn play(&self, s: &Sound) {
            if let Ok(mut all) = self.playing.lock() {
                all.push((s.clone(), 0.0));
            }
        }
    }
}

#[cfg(not(any(target_arch = "wasm32", windows, target_os = "macos")))]
mod out {
    pub struct Out;
    impl Out {
        pub fn open() -> Option<Self> {
            None
        }
        pub fn play(&self, _: &super::Sound) {}
    }
}
