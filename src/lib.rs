//! AudioFeel Phaser: multi-stage all-pass phaser with feedback, stereo spread and factory presets.

use nih_plug::prelude::*;
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub(crate) mod dsp;
mod editor;
pub mod presets;

use nih_plug_egui::EguiState;

use dsp::{allpass_coeff, lfo, swept_frequency, PhaserChannel};

/// Values the audio thread publishes for the editor's display.
pub struct Telemetry {
    pub phase: AtomicF32,
    pub sample_rate: AtomicF32,
}

impl Default for Telemetry {
    fn default() -> Self {
        Self { phase: AtomicF32::new(0.0), sample_rate: AtomicF32::new(44_100.0) }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageCount {
    #[name = "2"]
    Two,
    #[name = "4"]
    Four,
    #[name = "6"]
    Six,
    #[name = "8"]
    Eight,
    #[name = "12"]
    Twelve,
}

impl StageCount {
    fn count(self) -> usize {
        match self {
            StageCount::Two => 2,
            StageCount::Four => 4,
            StageCount::Six => 6,
            StageCount::Eight => 8,
            StageCount::Twelve => 12,
        }
    }
}

#[derive(Params)]
pub struct PhaserParams {
    /// Editor window state, saved with the project.
    #[persist = "editor-state"]
    editor_state: Arc<EguiState>,

    #[id = "rate"]
    pub rate: FloatParam,
    #[id = "depth"]
    pub depth: FloatParam,
    #[id = "center"]
    pub center: FloatParam,
    #[id = "feedback"]
    pub feedback: FloatParam,
    #[id = "stereo"]
    pub stereo: FloatParam,
    #[id = "stages"]
    pub stages: EnumParam<StageCount>,
    #[id = "mix"]
    pub mix: FloatParam,
    #[id = "invert"]
    pub invert: BoolParam,
}

impl Default for PhaserParams {
    fn default() -> Self {
        Self {
            editor_state: editor::default_state(),
            rate: FloatParam::new(
                "Rate",
                0.5,
                FloatRange::Skewed { min: 0.02, max: 10.0, factor: FloatRange::skew_factor(-2.0) },
            )
            .with_smoother(SmoothingStyle::Logarithmic(50.0))
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            depth: FloatParam::new("Depth", 1.5, FloatRange::Linear { min: 0.0, max: 3.0 })
                .with_smoother(SmoothingStyle::Linear(30.0))
                .with_unit(" oct")
                .with_value_to_string(formatters::v2s_f32_rounded(2)),
            center: FloatParam::new(
                "Center",
                800.0,
                FloatRange::Skewed { min: 100.0, max: 6000.0, factor: FloatRange::skew_factor(-2.0) },
            )
            .with_smoother(SmoothingStyle::Logarithmic(30.0))
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            feedback: FloatParam::new("Feedback", 0.3, FloatRange::Linear { min: -0.95, max: 0.95 })
                .with_smoother(SmoothingStyle::Linear(30.0))
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            stereo: FloatParam::new("Stereo", 90.0, FloatRange::Linear { min: 0.0, max: 180.0 })
                .with_unit(" deg")
                .with_value_to_string(formatters::v2s_f32_rounded(0)),
            stages: EnumParam::new("Stages", StageCount::Four),
            mix: FloatParam::new("Mix", 0.7, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_smoother(SmoothingStyle::Linear(20.0))
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            invert: BoolParam::new("Invert", false),
        }
    }
}

pub struct Phaser {
    params: Arc<PhaserParams>,
    telemetry: Arc<Telemetry>,
    sample_rate: f32,
    phase: f32,
    channels: [PhaserChannel; 2],
}

impl Default for Phaser {
    fn default() -> Self {
        Self {
            params: Arc::new(PhaserParams::default()),
            telemetry: Arc::new(Telemetry::default()),
            sample_rate: 44_100.0,
            phase: 0.0,
            channels: [PhaserChannel::default(); 2],
        }
    }
}

impl Plugin for Phaser {
    const NAME: &'static str = "AudioFeel Phaser";
    const VENDOR: &'static str = "AudioFeel";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(1),
            ..AudioIOLayout::const_default()
        },
    ];

    const MIDI_INPUT: MidiConfig = MidiConfig::None;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(
            self.params.clone(),
            self.telemetry.clone(),
            self.params.editor_state.clone(),
        )
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        self.sample_rate = buffer_config.sample_rate;
        self.telemetry.sample_rate.store(self.sample_rate, Ordering::Relaxed);
        true
    }

    fn reset(&mut self) {
        self.phase = 0.0;
        for ch in &mut self.channels {
            ch.reset();
        }
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let n_stages = self.params.stages.value().count();
        let invert = self.params.invert.value();
        let stereo_offset = self.params.stereo.value() / 360.0;

        for mut channel_samples in buffer.iter_samples() {
            let rate = self.params.rate.smoothed.next();
            let depth = self.params.depth.smoothed.next();
            let center = self.params.center.smoothed.next();
            let feedback = self.params.feedback.smoothed.next();
            let mix = self.params.mix.smoothed.next();

            self.phase += rate / self.sample_rate;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }

            for (idx, sample) in channel_samples.iter_mut().enumerate().take(2) {
                let offset = if idx == 1 { stereo_offset } else { 0.0 };
                let ph = (self.phase + offset).fract();
                let f = swept_frequency(center, depth, lfo(ph));
                let coeff = allpass_coeff(f, self.sample_rate);

                let dry = *sample;
                let wet = self.channels[idx].process_wet(dry, coeff, n_stages, feedback);
                let wet = if invert { -wet } else { wet };
                // At mix = 1 the output is an equal dry/wet sum, which gives the deepest notches.
                let w = mix * 0.5;
                *sample = dry * (1.0 - w) + wet * w;
            }
        }

        self.telemetry.phase.store(self.phase, Ordering::Relaxed);
        ProcessStatus::Normal
    }
}

impl Vst3Plugin for Phaser {
    const VST3_CLASS_ID: [u8; 16] = *b"AudioFeelPhaser1";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Modulation];
}

nih_export_vst3!(Phaser);

#[cfg(test)]
mod tests {
    use super::presets::PRESETS;

    #[test]
    fn preset_values_are_within_parameter_ranges() {
        for p in PRESETS {
            assert!((0.02..=10.0).contains(&p.rate_hz), "{}", p.name);
            assert!((0.0..=3.0).contains(&p.depth_oct), "{}", p.name);
            assert!((100.0..=6000.0).contains(&p.center_hz), "{}", p.name);
            assert!((-0.95..=0.95).contains(&p.feedback), "{}", p.name);
            assert!((0.0..=180.0).contains(&p.stereo_deg), "{}", p.name);
            assert!((0.0..=1.0).contains(&p.mix), "{}", p.name);
        }
    }
}
