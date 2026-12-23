# cuefx

Procedural, cut-accurate transitions & micro-SFX generator written in pure Rust.

**Zero bundled WAV files.** Built for video editors, ads, Shorts/Reels, FilmCraft, SoundCraft, CapCut, and music pipelines — every whoosh, riser, fall, sub-drop, impact, reverse swell, pop, click, chime, shutter, glitch, and tape-stop is synthesized deterministically to the exact millisecond (and aligned by `peak_at_ms` so transitions hit squarely on video cuts).

## Highlights

- **Exact cut alignment:** Specify `duration_ms` natively (zero stretching artifacts) and place cues by `peak_at_ms` so whooshes peak and risers cut on the exact frame.
- **Deterministic & key-locked:** Same preset + same `--seed` = byte-identical WAV output; tonal cues tune cleanly to `root_hz` / `freq_hz`.
- **Single SFX stem renderer:** `cuefx timeline` compiles a JSON cue sheet into one sample-accurate stereo WAV stem ready for FilmCraft, SoundCraft, CapCut, Premiere, or `ffmpeg`.
- **Dependency-free MCP server:** `cuefx mcp` runs over stdin/stdout alongside `soundbed mcp` and `soundcraft-cli mcp`.

## 12 Built-In Cue Engines

| Category | Type | Description |
|---|---|---|
| **Transitions** | `whoosh` | Stereo sweeping air whoosh (`pan_dir`, `sharpness`, `peak_hz`) |
| | `riser` | Tension builder sweeping toward the cut point (`tonal_mix`, `root_hz`) |
| | `fall` | Downlifter releasing tension after a reveal or drop |
| | `sub_drop` | Clean pitch-dropping sub-bass boom with optional warm drive |
| | `impact` | Dramatic slam: sub punch + transient noise burst + damped room tail |
| | `swell` | Reverse-style exponential wash cutting cleanly on the final frame |
| **Micro-SFX** | `pop` | Rounded bubble/pop for captions, icons, and social reveals |
| | `click` | Crisp subtle UI tap |
| | `chime` | Key-locked soft bell chime for callouts and stats |
| | `shutter` | Mechanical two-stage camera shutter snap |
| | `glitch` | Short digital stutter/blip accent for jump cuts |
| | `tape_stop` | Analog tape brake / pitch-down stop |

## Quick Start

```bash
cargo build --release

# List starter presets
./target/release/cuefx preset list

# Render a single cue with exact duration & JSON report
./target/release/cuefx render presets/whoosh_whip.json renders/whoosh.wav --duration-ms 850 --json

# Render a sample-accurate stereo SFX stem from a timeline cue sheet
./target/release/cuefx timeline examples/ad_timeline.json renders/ad_stem.wav --json
```

## MCP Server

```json
{
  "mcpServers": {
    "cuefx": {
      "command": "/path/to/cuefx",
      "args": ["mcp"]
    }
  }
}
```

Tools: `list_presets`, `render_cue`, `render_timeline`.

## Development

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## License

Dual-licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option.
