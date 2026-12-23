# cuefx Architecture

`cuefx` is a **pure Rust, zero-WAV** procedural sound-effects engine designed for exact timeline/cut alignment in video editing (FilmCraft, CapCut, Premiere, DaVinci), ads, Shorts/Reels, music production, and AI agent pipelines via MCP.

## Workspace Layout

```text
cuefx/
├── Cargo.toml
├── crates/
│   ├── cuefx-core/        # Pure Rust DSP, preset schema, and sample-accurate timeline mixer
│   └── cuefx-cli/         # CLI (`render`, `timeline`, `preset`) + stdio MCP server (`mcp`)
├── presets/               # 17 starter .json presets
├── examples/              # Sample timeline cue sheet (`ad_timeline.json`)
├── skills/cuefx/SKILL.md  # Agent skill instructions (Antigravity / Claude Code / Cursor)
└── docs/architecture.md
```

## Core Design Principles

1. **Deterministic & reproducible:** Every cue uses `SplitMix64` seeded PRNG. Same preset + same `seed` = byte-identical output on macOS, Linux, and Windows.
2. **Exact duration & tempo sync:** Cues synthesize natively at `duration_ms` (or exact 4/4 bars via `bpm` + `bars`) — zero time-stretching artifacts.
3. **Cut-aligned placement (`peak_at_ms`):** `peak_fraction(fx)` maps each engine's perceptual climax (`0.5` for `whoosh`, `0.98` for `riser`/`swell`, `0.35` for `zoom_swipe`/`paper_swish`, `0.0` for impacts/pops) so editors and AI agents can align transitions squarely on video cuts.
4. **Peak-normalized safety:** Every cue normalizes cleanly to `preset.peak_db` (guaranteed `<= 0 dBFS`), and `render_timeline` applies gentle `tanh` soft-limiting only if overlapping cues exceed `0.99`.
5. **Cross-platform & dependency-free:** Zero `unsafe`, zero OS-specific code, zero C/C++ build deps.

## Adding a New Cue Engine

1. Add a variant to `FxKind` in `crates/cuefx-core/src/preset.rs` and validate its numeric fields with `check(..., v)?`.
2. Add its `peak_fraction` mapping and synthesis branch in `crates/cuefx-core/src/synth.rs`.
3. Add the variant to `all_fx()` in `crates/cuefx-core/src/lib.rs` (verifies finiteness, determinism, frame count, and peak normalization).
4. Add a starter `.json` preset in `presets/`.
