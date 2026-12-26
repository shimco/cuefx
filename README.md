# cuefx

Procedural, cut-accurate transitions, micro-SFX, and audio-clip transformer written in pure Rust.

**Zero bundled WAV files.** Built for video editors, YouTubers, ads, Shorts/Reels, FilmCraft, SoundCraft, CapCut, and music pipelines — synthesize 25 deterministic FX engines to the exact millisecond (aligned by `peak_at_ms`), or feed any existing `.wav` into `cuefx transform` to turn it into a custom reverse swell, tape-stop, filter whoosh, or stutter.

## Highlights

- **Exact cut alignment & tempo sync:** Specify `duration_ms` natively or `--bpm` + `--bars` for exact 4/4 bar lengths — zero stretching artifacts. Place cues by `peak_at_ms` so whooshes peak and risers cut on the exact frame.
- **Built-in variations:** `--variations N` outputs `N` uniquely seeded takes in one call so you never repeat the exact same swoosh twice in a video.
- **Transform real audio (`cuefx transform`):** Turn any `.wav` clip (voice, guitar chord, door slam) into a `reverse_swell`, `tape_stop`, `filter_whoosh`, or `stutter`.
- **Single SFX stem renderer:** `cuefx timeline` compiles a JSON cue sheet into one sample-accurate stereo WAV stem ready for FilmCraft, SoundCraft, CapCut, Premiere, or `ffmpeg`.
- **Full MCP parity:** `cuefx mcp` runs over stdin/stdout with 6 tools (`list_presets`, `get_preset`, `save_preset`, `render_cue`, `render_timeline`, `transform_audio`).

## 25 Built-In Cue Engines

| Category | Type | Description |
|---|---|---|
| **Transitions** | `whoosh` | Stereo sweeping air whoosh (`pan_dir`, `sharpness`, `peak_hz`) |
| | `riser` | Tension builder sweeping toward the cut point (`tonal_mix`, `root_hz`) |
| | `fall` | Downlifter releasing tension after a reveal or drop |
| | `sub_drop` | Clean pitch-dropping sub-bass boom with optional warm drive |
| | `impact` | Dramatic slam: sub punch + transient noise burst + damped room tail |
| | `swell` | Reverse-style exponential wash cutting cleanly on the final frame |
| | `reverse_cymbal` | Airy metallic shimmer wash cutting cleanly on the final frame |
| | `shepard` | Endless hypnotic Shepard/Risset rising or falling pitch sweep |
| | `zoom_swipe` | Tight focused camera zoom / pan swipe |
| **Micro-SFX & Foley** | `pop` | Rounded bubble/pop for captions, icons, and social reveals |
| | `click` | Crisp subtle UI tap |
| | `mouse_click` | Tactile single/double mouse click for screen recordings |
| | `chime` | Key-locked soft bell chime for callouts and stats |
| | `coin` | Bright two-note upward win / revenue / sparkle accent |
| | `buzzer` | Two-mode cue (`positive: true` = fifth ding, `false` = low buzz) |
| | `camera_beep` | Autofocus lock / record indicator beep for vlogs |
| | `shutter` | Mechanical two-stage camera shutter snap |
| | `paper_swish` | Crisp organic paper-turn / document slide foley |
| | `marker_stroke` | Felt-tip pen / highlighter swipe across paper |
| | `type_burst` | Humanized mechanical keyboard typing burst |
| | `clock_tick` | Suspenseful BPM-locked countdown ticking |
| | `heartbeat` | Low cinematic double-thump suspense pulse |
| | `glitch` | Short digital stutter/blip accent for jump cuts |
| | `tape_stop` | Analog tape brake / pitch-down stop |
| | `scratch` | Snappy DJ vinyl forward-back scratch accent |

## Install

### Homebrew (macOS & Linux)

```bash
brew install shimco/tap/cuefx
```

### Linux / Debian (Pre-built Tarball)

```bash
curl -fsSL https://github.com/shimco/cuefx/releases/latest/download/cuefx_linux_amd64.tar.gz \
  | tar -xz -C /tmp
sudo install -m 0755 /tmp/cuefx /usr/local/bin/cuefx
mkdir -p ~/.local/share/cuefx
cp -R /tmp/presets ~/.local/share/cuefx/
```

## Quick Start

```bash
cargo build --release

# List all 25 starter presets (auto-detects Homebrew pkgshare/presets)
cuefx preset list

# Render a single cue with exact duration & JSON report
cuefx render presets/whoosh_whip.json out/whoosh.wav --duration-ms 850 --json

# Render a 2-bar riser at 120 BPM (exact 4000 ms)
cuefx render presets/riser_2s.json out/riser.wav --bpm 120 --bars 2 --json

# Render 3 uniquely seeded variations in one command
cuefx render presets/paper_turn.json out/page.wav --variations 3 --json

# Transform any WAV clip into a reverse swell or tape-stop
cuefx transform in/chord.wav out/chord_swell.wav --mode reverse-swell --json

# Render a sample-accurate stereo SFX stem from a timeline cue sheet
cuefx timeline examples/ad_timeline.json out/ad_stem.wav --json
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

Tools: `list_presets`, `get_preset`, `save_preset`, `render_cue`, `render_timeline`, `transform_audio`.

See [docs/architecture.md](docs/architecture.md) for the DSP design and [skills/cuefx/SKILL.md](skills/cuefx/SKILL.md) for AI agent usage instructions.

## Development

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## License

Dual-licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option.
