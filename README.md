# AudioFeel Phaser

A multi-stage all-pass phaser, as a VST3 plugin for Windows (tested in Ableton Live). Written in Rust with [nih-plug](https://github.com/robbert-vdh/nih-plug) and an egui editor.

## Features
- 2, 4, 6, 8 or 12 all-pass stages swept by a sine LFO
- Rate, depth (in octaves), centre frequency, feedback (negative or positive), stereo phase offset, dry/wet mix and polarity invert
- 9 factory presets, browsable from the editor (previous / next / drop-down), automatable and saved with the host project
- Live frequency-response display: the curve follows the LFO, with a marker on the frequency being swept (left bright, right dim)

## Build
Requires Rust (stable) and the MSVC build tools on Windows.

```powershell
cargo test --lib
cargo xtask bundle audiofeel_phaser --release
```

The bundle is written to `target/bundled/AudioFeel Phaser.vst3`. Copy it to `C:\Program Files\Common Files\VST3` (needs an administrator PowerShell), then rescan plugins in your host.

## Licence
GPL-3.0-or-later. The VST3 export of nih-plug goes through the GPLv3 `vst3-sys` bindings, so any distributed build of a plugin made this way must comply with the GPLv3 (see the [nih-plug licensing notes](https://github.com/robbert-vdh/nih-plug#licensing)).

VST is a registered trademark of Steinberg Media Technologies GmbH.
