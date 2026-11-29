//! The game's sounds. Everything is synthesised as it plays: there are no audio files.
//!
//! Browsers let audio start only after the person has interacted with the page, so the
//! context is created on the first pointer or key event. The mute setting is kept.
use wasm_bindgen::JsValue;
use web_sys::{AudioContext, AudioContextState, AudioScheduledSourceNode, BiquadFilterType, OscillatorType};

/// The sounds the game makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// A piece is selected.
    Select,
    /// A piece moves to an empty square.
    Move,
    /// A piece captures.
    Capture,
    Win,
    Lose,
    Draw,
    /// A button or another control is used.
    Click,
    /// Something went wrong.
    Error,
}

const STORED_MUTE: &str = "jungle.muted";

pub struct Sounds {
    context: Option<AudioContext>,
    muted: bool,
}
impl Sounds {
    /// Reads the stored mute setting. No audio starts until [`Sounds::unlock`].
    pub fn load() -> Self {
        let muted = stored_mute();
        Self { context: None, muted }
    }
    pub fn muted(&self) -> bool {
        self.muted
    }
    /// Switches sound on or off and returns the new state.
    pub fn toggle(&mut self) -> bool {
        self.muted = !self.muted;
        if let Some(storage) = web_sys::window().and_then(|window| window.local_storage().ok().flatten()) {
            let _ = storage.set_item(STORED_MUTE, if self.muted { "1" } else { "0" });
        }
        self.muted
    }
    /// Creates the audio context on the person's first interaction with the page.
    pub fn unlock(&mut self) {
        if self.context.is_none() {
            self.context = AudioContext::new().ok();
        }
        if let Some(context) = &self.context
            && context.state() == AudioContextState::Suspended
        {
            let _ = context.resume();
        }
    }
    pub fn play(&self, sound: Sound) {
        if self.muted {
            return;
        }
        let Some(context) = &self.context else {
            return;
        };
        let _ = match sound {
            Sound::Select => Self::tone(context, 660.0, 990.0, 0.06, 0.05, 0.0, OscillatorType::Sine),
            Sound::Click => Self::tone(context, 520.0, 440.0, 0.05, 0.05, 0.0, OscillatorType::Triangle),
            Sound::Move => Self::knock(context),
            Sound::Capture => Self::impact(context),
            Sound::Win => [523.25, 659.25, 783.99, 1046.5].iter().enumerate().try_for_each(|(index, hz)| {
                Self::tone(context, *hz, *hz, 0.22, 0.08, index as f64 * 0.11, OscillatorType::Triangle)
            }),
            Sound::Lose => Self::tone(context, 220.0, 110.0, 0.5, 0.07, 0.0, OscillatorType::Sine)
                .and_then(|_| Self::tone(context, 165.0, 82.0, 0.6, 0.06, 0.25, OscillatorType::Sine)),
            Sound::Draw => Self::tone(context, 392.0, 392.0, 0.2, 0.06, 0.0, OscillatorType::Triangle)
                .and_then(|_| Self::tone(context, 392.0, 392.0, 0.3, 0.06, 0.25, OscillatorType::Triangle)),
            Sound::Error => Self::tone(context, 138.0, 110.0, 0.18, 0.06, 0.0, OscillatorType::Sawtooth),
        };
    }

    /// A wooden knock: a short drop in pitch with a breath of noise.
    fn knock(context: &AudioContext) -> Result<(), JsValue> {
        Self::tone(context, 260.0, 150.0, 0.09, 0.2, 0.0, OscillatorType::Triangle)?;
        Self::noise(context, 0.04, 0.07, 1400.0, 0.0)
    }
    /// A heavier blow for a capture, with a glint of metal.
    fn impact(context: &AudioContext) -> Result<(), JsValue> {
        Self::tone(context, 150.0, 62.0, 0.2, 0.3, 0.0, OscillatorType::Sine)?;
        Self::noise(context, 0.09, 0.16, 900.0, 0.0)?;
        Self::tone(context, 880.0, 330.0, 0.16, 0.04, 0.02, OscillatorType::Square)
    }
    /// One note that glides from `from` to `to` hertz.
    fn tone(
        context: &AudioContext,
        from: f64,
        to: f64,
        seconds: f64,
        gain: f32,
        delay: f64,
        wave: OscillatorType,
    ) -> Result<(), JsValue> {
        let oscillator = context.create_oscillator()?;
        let volume = context.create_gain()?;
        let start = context.current_time() + delay;
        oscillator.set_type(wave);
        oscillator.frequency().set_value_at_time(from as f32, start)?;
        oscillator.frequency().exponential_ramp_to_value_at_time(to.max(1.0) as f32, start + seconds)?;
        volume.gain().set_value_at_time(0.0, start)?;
        volume.gain().linear_ramp_to_value_at_time(gain, start + 0.008)?;
        volume.gain().exponential_ramp_to_value_at_time(0.0001, start + seconds)?;
        oscillator.connect_with_audio_node(&volume)?;
        volume.connect_with_audio_node(&context.destination())?;
        oscillator.start_with_when(start)?;
        oscillator.stop_with_when(start + seconds + 0.03)?;
        Ok(())
    }
    /// A burst of white noise through a low-pass filter.
    fn noise(context: &AudioContext, seconds: f64, gain: f32, cutoff: f32, delay: f64) -> Result<(), JsValue> {
        let frames = (seconds * 44_100.0) as u32;
        let buffer = context.create_buffer(1, frames.max(1), 44_100.0)?;
        // A simple deterministic noise: no randomness is needed for a hiss.
        let mut state = 0x1234_5678u32;
        let samples: Vec<f32> = (0..frames.max(1))
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                (state >> 8) as f32 / 8_388_608.0 - 1.0
            })
            .collect();
        buffer.copy_to_channel(&samples, 0)?;
        let source = context.create_buffer_source()?;
        source.set_buffer(Some(&buffer));
        let filter = context.create_biquad_filter()?;
        filter.set_type(BiquadFilterType::Lowpass);
        filter.frequency().set_value_at_time(cutoff, context.current_time())?;
        let volume = context.create_gain()?;
        let start = context.current_time() + delay;
        volume.gain().set_value_at_time(gain, start)?;
        volume.gain().exponential_ramp_to_value_at_time(0.0001, start + seconds)?;
        source.connect_with_audio_node(&filter)?;
        filter.connect_with_audio_node(&volume)?;
        volume.connect_with_audio_node(&context.destination())?;
        source.start_with_when(start)?;
        AudioScheduledSourceNode::from(source).stop_with_when(start + seconds)?;
        Ok(())
    }
}

/// The mute setting the person chose last time, if any.
fn stored_mute() -> bool {
    web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(STORED_MUTE).ok().flatten())
        .is_some_and(|value| value == "1")
}
