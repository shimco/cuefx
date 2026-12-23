# cuefx

Procedural, cut-accurate transitions & micro-SFX generator written in pure Rust.

**Zero bundled WAV files.** Built for video editors, YouTubers, ads, Shorts/Reels, FilmCraft, SoundCraft, CapCut, and music pipelines — every whoosh, riser, fall, sub-drop, impact, reverse swell, pop, click, chime, shutter, glitch, tape-stop, clock tick, typing burst, zoom swipe, buzzer, and paper swish is synthesized deterministically to the exact millisecond (and aligned by `peak_at_ms` so transitions hit squarely on video cuts).

## Highlights

- **Exact cut alignment & tempo sync:** Specify `duration_ms` natively or `--bpm` + `--bars` for exact 4/4 bar lengths — zero stretching artifacts. Place cues by `peak_at_ms` so whooshes peak and risers cut on the exact frame.
- **Built-in variations:** `--variations N` outputs `N` uniquely seeded takes in one call so you never repeat the exact same swoosh twice in a video.
- **Deterministic & key-locked:** Same preset + same `--seed` = byte-identical WAV output; tonal cues tune cleanly to `root_hz` / `freq_hz`.
- **Single SFX stem renderer:** `cuefx timeline` compiles a JSON cue sheet into one sample-accurate stereo WAV stem ready for FilmCraft, SoundCraft, CapCut, Premiere, or `ffmpeg`.
- **Dependency-free MCP server:** `cuefx mcp` runs over stdin/stdout alongside `soundbed mcp` and `soundcraft-cli mcp`.

## 17 Built-In Cue Engines

| Category | Type | Description |
|---|---|---|
| **Transitions** | `whoosh` | Stereo sweeping air whoosh (`pan_dir`, `sharpness`, `peak_hz`) |
| | `riser` | Tension builder sweeping toward the cut point (`tonal_mix`, `root_hz`) |
| | `fall` | Downlifter releasing tension after a reveal or drop |
| | `sub_drop` | Clean pitch-dropping sub-bass boom with optional warm drive |
| | `impact` | Dramatic slam: sub punch + transient noise burst + damped room tail |
| | `swell` | Reverse-style exponential wash cutting cleanly on the final frame |
| | `zoom_swipe` | Tight focused camera zoom / pan swipe |
| **Micro-SFX & Foley** | `pop` | Rounded bubble/pop for captions, icons, and social reveals |
| | `click` | Crisp subtle UI tap |
| | `chime` | Key-locked soft bell chime for callouts and stats |
| | `shutter` | Mechanical two-stage camera shutter snap |
| | `paper_swish` | Crisp organic paper-turn / document slide foley |
| | `type_burst` | Humanized mechanical keyboard typing burst |
| | `clock_tick` | Suspenseful BPM-locked countdown ticking |
| | `buzzer` | Two-mode cue (`positive: true` = fifth ding, `false` = low buzz) |
| | `glitch` | Short digital stutter/blip accent for jump cuts |
| | `tape_stop` | Analog tape brake / pitch-down stop |

## Quick Start

```bash
cargo build --release

# List all 17 starter presets
./target/release/cuefx preset list

# Render a single cue with exact duration & JSON report
./target/release/cuefx render presets/whoosh_whip.json renders/whoosh.wav --duration-ms 850 --json

# Render a 2-bar riser at 120 BPM (exact 4000 ms)
./target/release/cuefx render presets/riser_2s.json renders/riser.wav --bpm 120 --bars 2 --json

# Render 3 uniquely seeded whoosh variations in one command
./target/release/cuefx render presets/whoosh_whip.json renders/whoosh.wav --variations 3 --json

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

Tools: `list_presets`, `render_cue` (supports `duration_ms`, `bpm` + `bars`, `variations`), `render_timeline`.

See [docs/architecture.md](docs/architecture.md) for the DSP design and [skills/cuefx/SKILL.md](skills/cuefx/SKILL.md) for AI agent usage instructions.

## Development

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## License

Dual-licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option.
