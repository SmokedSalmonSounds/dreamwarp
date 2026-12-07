use nih_plug::prelude::*;
use std::num::NonZeroU32;
use std::sync::Arc;

mod dsp;
mod editor;
pub mod engine;
pub mod presets;

use engine::{Engine, Settings, MAX_ECHO_MS};
use presets::{EchoDivision, LfoDivision};

pub struct Dreamwarp {
    params: Arc<DreamwarpParams>,
    engine: Engine,
}

#[derive(Params)]
pub struct DreamwarpParams {
    #[persist = "editor-state"]
    pub editor_state: Arc<nih_plug_egui::EguiState>,

    #[id = "trip"]
    pub trip: FloatParam,
    #[id = "rate"]
    pub rate: FloatParam,
    #[id = "rsync"]
    pub rate_sync: BoolParam,
    #[id = "rdiv"]
    pub rate_div: EnumParam<LfoDivision>,
    #[id = "warp"]
    pub warp: FloatParam,
    #[id = "phaser"]
    pub phaser: FloatParam,
    #[id = "reso"]
    pub resonance: FloatParam,
    #[id = "echo"]
    pub echo: FloatParam,
    #[id = "etime"]
    pub echo_time: FloatParam,
    #[id = "esync"]
    pub echo_sync: BoolParam,
    #[id = "ediv"]
    pub echo_div: EnumParam<EchoDivision>,
    #[id = "efb"]
    pub feedback: FloatParam,
    #[id = "space"]
    pub space: FloatParam,
    #[id = "decay"]
    pub decay: FloatParam,
    #[id = "shimmer"]
    pub shimmer: FloatParam,
    #[id = "width"]
    pub width: FloatParam,
    #[id = "mix"]
    pub mix: FloatParam,
    #[id = "gain"]
    pub gain: FloatParam,
}

fn percent(name: &str, default: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0.0, max })
        .with_smoother(SmoothingStyle::Linear(30.0))
        .with_unit("%")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

impl Default for DreamwarpParams {
    fn default() -> Self {
        let d = Settings::default();
        Self {
            editor_state: editor::default_state(),

            trip: percent("Trip", d.trip, 1.0),
            rate: FloatParam::new(
                "Rate",
                d.rate_hz,
                FloatRange::Skewed {
                    min: 0.02,
                    max: 8.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(50.0))
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            rate_sync: BoolParam::new("Rate Sync", false),
            rate_div: EnumParam::new("Rate Division", LfoDivision::TwoBars),
            warp: percent("Warp", d.warp, 1.0),
            phaser: percent("Phaser", d.phaser, 1.0),
            resonance: percent("Resonance", d.resonance, 0.9),
            echo: percent("Echo", d.echo, 1.0),
            echo_time: FloatParam::new(
                "Echo Time",
                d.echo_time_ms,
                FloatRange::Skewed {
                    min: 20.0,
                    max: MAX_ECHO_MS,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            // Slow smoothing: turning this knob gives a tape-style pitch glide.
            .with_smoother(SmoothingStyle::Logarithmic(150.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            echo_sync: BoolParam::new("Echo Sync", true),
            echo_div: EnumParam::new("Echo Division", EchoDivision::EighthDotted),
            feedback: percent("Feedback", d.feedback, 0.95),
            space: percent("Space", d.space, 1.0),
            decay: FloatParam::new(
                "Decay",
                d.decay_s,
                FloatRange::Skewed {
                    min: 0.3,
                    max: 20.0,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_smoother(SmoothingStyle::Linear(200.0))
            .with_unit(" s")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            shimmer: percent("Shimmer", d.shimmer, 1.0),
            width: percent("Width", d.width, 2.0),
            mix: percent("Mix", d.mix, 1.0),
            gain: FloatParam::new(
                "Output",
                util::db_to_gain(0.0),
                FloatRange::Skewed {
                    min: util::db_to_gain(-24.0),
                    max: util::db_to_gain(12.0),
                    factor: FloatRange::gain_skew_factor(-24.0, 12.0),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(50.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_gain_to_db(1))
            .with_string_to_value(formatters::s2v_f32_gain_to_db()),
        }
    }
}

impl Default for Dreamwarp {
    fn default() -> Self {
        Self {
            params: Arc::new(DreamwarpParams::default()),
            engine: Engine::new(44_100.0),
        }
    }
}

impl Plugin for Dreamwarp {
    const NAME: &'static str = "Dreamwarp";
    const VENDOR: &'static str = "SmokedSalmonSounds";
    const URL: &'static str = "https://github.com/SmokedSalmonSounds/dreamwarp";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: NonZeroU32::new(2),
        main_output_channels: NonZeroU32::new(2),
        aux_input_ports: &[],
        aux_output_ports: &[],
        names: PortNames::const_default(),
    }];

    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(self.params.clone())
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        self.engine = Engine::new(buffer_config.sample_rate);
        true
    }

    fn reset(&mut self) {
        self.engine.reset();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let p = &self.params;
        // Tempo-synced values are worked out once per buffer from the host BPM.
        let bpm = context.transport().tempo.unwrap_or(120.0) as f32;
        let synced_rate = p.rate_sync.value().then(|| p.rate_div.value().hz(bpm));
        let synced_echo = p
            .echo_sync
            .value()
            .then(|| p.echo_div.value().ms(bpm).min(MAX_ECHO_MS));
        for mut frame in buffer.iter_samples() {
            let s = Settings {
                trip: p.trip.smoothed.next(),
                rate_hz: synced_rate.unwrap_or(p.rate.smoothed.next()),
                warp: p.warp.smoothed.next(),
                phaser: p.phaser.smoothed.next(),
                resonance: p.resonance.smoothed.next(),
                echo: p.echo.smoothed.next(),
                echo_time_ms: synced_echo.unwrap_or(p.echo_time.smoothed.next()),
                feedback: p.feedback.smoothed.next(),
                space: p.space.smoothed.next(),
                decay_s: p.decay.smoothed.next(),
                shimmer: p.shimmer.smoothed.next(),
                width: p.width.smoothed.next(),
                mix: p.mix.smoothed.next(),
                out_gain: p.gain.smoothed.next(),
            };
            let mut ch = frame.iter_mut();
            if let (Some(l), Some(r)) = (ch.next(), ch.next()) {
                let (ol, or) = self.engine.process(*l, *r, &s);
                *l = ol;
                *r = or;
            }
        }
        // Keep processing after the input stops so echo/reverb tails ring out.
        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for Dreamwarp {
    const CLAP_ID: &'static str = "com.smokedsalmonsounds.dreamwarp";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Psychedelic multi-effect: warp, phaser, tape echo and shimmer space");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Stereo,
        ClapFeature::Phaser,
        ClapFeature::Delay,
        ClapFeature::Reverb,
    ];
}

impl Vst3Plugin for Dreamwarp {
    const VST3_CLASS_ID: [u8; 16] = *b"DreamwarpPsyFx01";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[
        Vst3SubCategory::Fx,
        Vst3SubCategory::Modulation,
        Vst3SubCategory::Reverb,
    ];
}

nih_export_clap!(Dreamwarp);
nih_export_vst3!(Dreamwarp);
