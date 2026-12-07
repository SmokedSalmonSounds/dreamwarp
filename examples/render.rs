//! Offline demo: run audio through every factory preset and write WAV files.
//!
//!   cargo run --release --example render                 # uses a built-in synth riff
//!   cargo run --release --example render -- my_loop.wav  # uses your own file
//!
//! Output goes to target/demo/. Tempo-synced values assume 120 BPM.

use dreamwarp::engine::Engine;
use dreamwarp::presets::PRESETS;
use std::f32::consts::TAU;
use std::path::Path;

const BPM: f32 = 120.0;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (sr, input) = match std::env::args().nth(1) {
        Some(path) => read_wav(&path)?,
        None => (48_000, synth_riff(48_000)),
    };
    // Pad with 4 s of silence so the tails ring out.
    let mut input = input;
    input.extend(std::iter::repeat([0.0, 0.0]).take(sr as usize * 4));

    let out_dir = Path::new("target/demo");
    std::fs::create_dir_all(out_dir)?;
    write_wav(&out_dir.join("00 - Dry.wav"), sr, &input)?;
    let dry_rms = rms_db(&input);
    println!("dry: rms {dry_rms:.1} dBFS");

    for (i, preset) in PRESETS.iter().enumerate() {
        let mut s = preset.settings;
        if let Some(d) = preset.echo_sync {
            s.echo_time_ms = d.ms(BPM);
        }
        if let Some(d) = preset.rate_sync {
            s.rate_hz = d.hz(BPM);
        }
        let mut engine = Engine::new(sr as f32);
        let mut out: Vec<[f32; 2]> = input
            .iter()
            .map(|&[l, r]| {
                let (a, b) = engine.process(l, r, &s);
                [a, b]
            })
            .collect();

        let peak = out.iter().flatten().fold(0.0f32, |m, x| m.max(x.abs()));
        let wet_rms = rms_db(&out);
        if peak > 0.98 {
            let g = 0.98 / peak;
            out.iter_mut().flatten().for_each(|x| *x *= g);
        }
        let path = out_dir.join(format!("{:02} - {}.wav", i + 1, preset.name));
        write_wav(&path, sr, &out)?;
        println!(
            "{}  (peak {:.2}, {:+.1} dB vs dry)",
            path.display(),
            peak,
            wet_rms - dry_rms
        );
    }
    Ok(())
}

fn rms_db(frames: &[[f32; 2]]) -> f32 {
    let sum: f64 = frames.iter().flatten().map(|&x| (x as f64) * (x as f64)).sum();
    10.0 * (sum / (frames.len() * 2) as f64).log10() as f32
}

/// A little minor-key pluck arpeggio, so the effects have something to chew on.
fn synth_riff(sr: u32) -> Vec<[f32; 2]> {
    let sr_f = sr as f32;
    let step = 60.0 / BPM / 2.0; // eighth notes
    // A minor 7 -> F major 7 -> C major -> G
    let chords: [[f32; 4]; 4] = [
        [57.0, 60.0, 64.0, 67.0],
        [53.0, 57.0, 60.0, 64.0],
        [48.0, 52.0, 55.0, 60.0],
        [55.0, 59.0, 62.0, 67.0],
    ];
    let pattern = [0, 1, 2, 3, 2, 1, 3, 2];
    let mut notes = Vec::new();
    for (bar, chord) in chords.iter().enumerate() {
        for (k, &idx) in pattern.iter().enumerate() {
            let t = (bar * 8 + k) as f32 * step;
            notes.push((t, chord[idx] + 12.0));
        }
    }
    let len = (notes.len() as f32 * step * sr_f) as usize;
    let mut out = vec![[0.0f32; 2]; len];
    for (start, midi) in notes {
        let f = 440.0 * 2f32.powf((midi - 69.0) / 12.0);
        let s0 = (start * sr_f) as usize;
        let mut lp = 0.0f32;
        for n in 0..(sr_f * 0.6) as usize {
            let Some(frame) = out.get_mut(s0 + n) else { break };
            let t = n as f32 / sr_f;
            let saw = 2.0 * (f * t).fract() - 1.0;
            let sq = (TAU * f * 0.5 * t).sin().signum() * 0.3;
            // Envelope-driven lowpass for a plucky tone.
            let env = (-t * 7.0).exp();
            lp += (0.02 + 0.3 * env) * (saw + sq - lp);
            let v = lp * env * 0.25;
            frame[0] += v;
            frame[1] += v;
        }
    }
    out
}

fn read_wav(path: &str) -> Result<(u32, Vec<[f32; 2]>), Box<dyn std::error::Error>> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1i64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| s.map(|v| v as f32 * scale))
                .collect::<Result<_, _>>()?
        }
    };
    let ch = spec.channels as usize;
    let frames = samples
        .chunks(ch)
        .map(|c| [c[0], if ch > 1 { c[1] } else { c[0] }])
        .collect();
    Ok((spec.sample_rate, frames))
}

fn write_wav(path: &Path, sr: u32, frames: &[[f32; 2]]) -> Result<(), hound::Error> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: sr,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec)?;
    for &[l, r] in frames {
        for x in [l, r] {
            w.write_sample((x.clamp(-1.0, 1.0) * 8_388_607.0) as i32)?;
        }
    }
    w.finalize()
}
