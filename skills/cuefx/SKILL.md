---
name: cuefx
description: Generate deterministic, cut-accurate procedural transitions, micro-SFX, and sample-accurate timeline SFX stems using `cuefx` (CLI or MCP).
---

# cuefx — Procedural Transitions & Micro-SFX

Use `cuefx` to synthesize royalty-free, non-repeating sound effects for video edits (FilmCraft, CapCut, Premiere, DaVinci, `ffmpeg`), ads, YouTube/Reels/Shorts, and music tracks — zero bundled WAV files.

## When to Use

- Adding transitions aligned to exact video cuts (`whoosh`, `riser`, `fall`, `sub_drop`, `impact`, `swell`, `zoom_swipe`)
- Adding social/tutorial accents (`pop`, `click`, `chime`, `shutter`, `paper_swish`, `type_burst`, `clock_tick`, `buzzer`, `glitch`, `tape_stop`)
- Rendering a single sample-accurate stereo SFX stem from a list of timestamps (`cuefx timeline` / MCP `render_timeline`)

## MCP Tools (`cuefx mcp`)

- `list_presets` — List `.json` presets in `dir` (default: `presets`).
- `render_cue` — Render one or more variations of a cue (`preset_path` or inline `preset`, `output_path`, optional `duration_ms` OR `bpm` + `bars`, `variations`, `seed`, `sample_rate`, `bit_depth`).
- `render_timeline` — Compile a `TimelineSheet` JSON object into a single stereo WAV stem. Use `peak_at_ms` to land whooshes/risers squarely on cuts, or `at_ms` for impacts/pops.

## CLI Quick Reference

```bash
# Single cue with exact duration
cuefx render presets/whoosh_whip.json out/whoosh.wav --duration-ms 850 --json

# Tempo-synced 2-bar riser at 120 BPM (exact 4000 ms)
cuefx render presets/riser_2s.json out/riser.wav --bpm 120 --bars 2 --json

# Generate 3 uniquely seeded takes (out/whoosh_v1.wav .. _v3.wav)
cuefx render presets/whoosh_whip.json out/whoosh.wav --variations 3 --json

# Compile a full SFX stem from a cue sheet
cuefx timeline examples/ad_timeline.json out/sfx_stem.wav --json
```

## Pairing Tips

- Use `cuefx` for **cut-accurate one-shot FX** and `soundbed` for **continuous ambient/lo-fi/binaural beds**.
- Keep transitions tasteful below dialogue (`gain_db: -6` to `-14` in `TimelineEvent`).
- Match tonal cues (`riser`, `fall`, `swell`, `chime`, `buzzer`) to the track's root frequency via `root_hz` / `freq_hz`.
- Always pass `--variations` when placing repeated whooshes/pops in one edit so it never sounds repetitive.
