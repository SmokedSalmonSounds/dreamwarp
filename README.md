# Dreamwarp

*by SmokedSalmonSounds*

<p align="center"><img src="docs/screenshot.png" alt="Dreamwarp plugin window in FL Studio" width="380"></p>

A psychedelic multi-effect plugin (VST3 + CLAP) for FL Studio and other DAWs, written in Rust with [nih-plug](https://github.com/robbert-vdh/nih-plug).

Free and open source. It runs on Windows, macOS (Apple Silicon and Intel) and Linux.

## Download

Grab the zip for your system from the **Releases** page, unzip it, and follow `INSTALL.txt`:

| System | File | Where the plugin goes |
|---|---|---|
| Windows | `Dreamwarp-windows.zip` | `C:\Program Files\Common Files\VST3\` |
| macOS | `Dreamwarp-macos-universal.zip` | `~/Library/Audio/Plug-Ins/VST3/` (then run the `xattr` command in INSTALL.txt) |
| Linux | `Dreamwarp-linux.zip` | `~/.vst3/` |

Then in FL Studio: **Options → Manage plugins → Find more plugins**, and load Dreamwarp on a mixer insert.

> **Windows note:** the Windows build is new and hasn't been tested in FL Studio yet. If something doesn't work, please [open an issue](https://github.com/SmokedSalmonSounds/dreamwarp/issues) with your Windows and FL Studio versions.

## Signal chain

```
in → Warp → Phaser → Ping-pong tape echo → Space (reverb + shimmer) → Width → Mix → out
```

| Control | What it does |
|---|---|
| **Trip** | Master intensity. 50% = knobs as set, 0% = bypass, 100% = every effect doubled. Automate it for build-ups. |
| **Rate** | Speed of the shared LFO (0.02–8 Hz). A random drift is added so the motion never repeats exactly. |
| **Warp** | Wobbly modulated delay: tape-style vibrato that turns into chorus/flange. |
| **Phaser** amount / resonance | 6-stage phaser sweeping 150 Hz–6 kHz, with left and right 90° apart so it swirls across the stereo field. |
| **Echo** amount / time / feedback | Ping-pong delay with tape wow and filtered, saturated repeats. Turning Time while it plays gives a tape pitch glide. |
| **Space** amount / decay / shimmer | Diffused, modulated 8-line reverb. Shimmer feeds an octave-up copy of the tail back in, for the "cathedral of light" sound. |
| **Width** / **Mix** / **Output** | Mid/side width, dry/wet, output gain. |

### Tempo sync

- **Echo Sync** (on by default) locks the echo to FL Studio's BPM using **Echo Division** (1/32 up to 1/2, including dotted and triplet values). Switch it off to use the free **Echo Time** knob.
- **Rate Sync** locks the LFO to the tempo, from one cycle per 1/4 note up to one per 16 bars (assumes 4/4).

### Presets

These buttons sit at the top of the plugin window: **Init, Gentle Haze, Liquid Dream, Kaleidoscope, Cathedral of Light, Total Melt**. They leave Output gain alone. To save your own sounds, use FL Studio's preset menu, which stores every parameter.

## Hear it without a DAW

```
cargo run --release --example render                # renders a built-in synth riff
cargo run --release --example render -- loop.wav    # or your own WAV
```

This writes one WAV per preset (plus the dry signal) to `target/demo/`, with tempo-synced values computed at 120 BPM.

## Build from source

### macOS

1. Install Rust once: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
2. `./scripts/install-mac.sh`
3. FL Studio → **Options → Manage plugins → Find more plugins**, then load **Dreamwarp** on a mixer insert.

### Windows

Install Rust from https://rustup.rs, then:

```
cargo xtask bundle dreamwarp --release
```

Copy `target\bundled\Dreamwarp.vst3` to `C:\Program Files\Common Files\VST3\` and rescan plugins in FL Studio.

## Tests

`cargo test` checks the tempo maths, that Trip = 0 is bit-transparent, that the worst-case settings stay finite and bounded at 44.1 and 96 kHz, and that the default settings produce a tail.

## Releasing

Every push to `main` builds Windows, macOS and Linux versions on GitHub Actions (download them from the run's *Artifacts*). To publish a release:

```
git tag v0.1.0 && git push origin v0.1.0
```

## License

GPL-3.0-or-later (see [LICENSE](LICENSE)). The VST3 bindings that nih-plug uses are GPLv3, so distributed VST3 builds must be GPLv3 as well.
