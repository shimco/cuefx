---
name: cuefx
description: Generate deterministic, cut-accurate procedural transitions, micro-SFX, audio-clip transforms, and sample-accurate timeline SFX stems using `cuefx` (CLI or MCP).
---

# cuefx — Procedural Transitions, Micro-SFX & Clip Transforms

Use `cuefx` to synthesize royalty-free, non-repeating sound effects for video edits (FilmCraft, CapCut, Premiere, DaVinci, `ffmpeg`), ads, YouTube/Reels/Shorts, and music tracks — zero bundled WAV files.

## When to Use

- Cut-aligned transitions (`whoosh`, `riser`, `fall`, `sub_drop`, `impact`, `swell`, `reverse_cymbal`, `shepard`, `zoom_swipe`)
- Social/tutorial foley & accents (`pop`, `click`, `mouse_click`, `chime`, `coin`, `buzzer`, `camera_beep`, `shutter`, `paper_swish`, `marker_stroke`, `type_burst`, `clock_tick`, `heartbeat`, `glitch`, `tape_stop`, `scratch`)
- Turning any existing `.wav` into a custom transition (`transform`: `reverse_swell`, `tape_stop`, `filter_whoosh`, `stutter`)
- Compiling a single sample-accurate stereo SFX stem from timed events (`timeline`)

## MCP Tools (`cuefx mcp`)

- `list_presets` — List `.json` presets (auto-detects Homebrew `pkgshare/presets`).
- `get_preset` — Read and validate a preset JSON file.
- `save_preset` — Validate and write a custom preset JSON file.
- `render_cue` — Render one or more variations (`duration_ms` OR `bpm` + `bars`, `variations`, `seed`, `sample_rate`, `bit_depth`).
- `render_timeline` — Compile a `TimelineSheet` JSON object into one stereo WAV stem (`peak_at_ms` or `at_ms`).
- `transform_audio` — Transform an existing WAV clip (`reverse_swell`, `tape_stop`, `filter_whoosh`, `stutter`).

## CLI Quick Reference

```bash
cuefx preset list
cuefx render presets/whoosh_whip.json out/whoosh.wav --duration-ms 850 --variations 3 --json
cuefx render presets/riser_2s.json out/riser.wav --bpm 120 --bars 2 --json
cuefx transform in/chord.wav out/chord_swell.wav --mode reverse-swell --json
cuefx timeline examples/ad_timeline.json out/sfx_stem.wav --json
```
