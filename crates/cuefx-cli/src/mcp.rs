//! Dependency-free MCP (JSON-RPC 2.0) server over stdio for `cuefx`.
//!
//! Pairs cleanly with `soundbed mcp`, `soundcraft-cli mcp`, and FilmCraft video pipelines.

use crate::{write_wav, BitDepth, RenderReport};
use cuefx_core::{render_cue, render_timeline, CuePreset, TimelineSheet};
use serde_json::{json, Value};
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

const PROTOCOL_VERSION: &str = "2024-11-05";

pub fn serve_stdio() -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line in stdin.lock().lines() {
        let line = line.map_err(|e| format!("stdin read error: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                write_json(
                    &mut out,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": Value::Null,
                        "error": { "code": -32700, "message": format!("parse error: {e}") }
                    }),
                )?;
                continue;
            }
        };
        if let Some(resp) = handle_request(&req) {
            write_json(&mut out, &resp)?;
        }
    }
    Ok(())
}

fn write_json(out: &mut impl Write, val: &Value) -> Result<(), String> {
    let line = serde_json::to_string(val).map_err(|e| format!("serialize error: {e}"))?;
    writeln!(out, "{line}").map_err(|e| format!("stdout write error: {e}"))?;
    out.flush().map_err(|e| format!("stdout flush error: {e}"))
}

fn handle_request(req: &Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or(Value::Null);
    if id.is_none() || method.starts_with("notifications/") {
        return None;
    }
    let id = id.unwrap_or(Value::Null);
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "cuefx", "version": env!("CARGO_PKG_VERSION") }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => call_tool(&params),
        _ => {
            return Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": format!("method not found: {method}") }
            }));
        }
    };
    match result {
        Ok(res) => Some(json!({ "jsonrpc": "2.0", "id": id, "result": res })),
        Err(msg) => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32602, "message": msg }
        })),
    }
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "list_presets",
            "description": "List available cuefx .json presets in a directory.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dir": { "type": "string", "description": "Directory to scan (default: presets)" }
                }
            }
        },
        {
            "name": "render_cue",
            "description": "Render one or more variations of a transition or micro-SFX cue deterministically to WAV. Supports exact duration_ms OR tempo-sync bpm + bars.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "preset_path": { "type": "string" },
                    "preset": { "type": "object" },
                    "output_path": { "type": "string" },
                    "duration_ms": { "type": "number" },
                    "bpm": { "type": "number" },
                    "bars": { "type": "number" },
                    "variations": { "type": "integer", "description": "Number of uniquely seeded takes (default: 1)" },
                    "sample_rate": { "type": "integer" },
                    "seed": { "type": "integer" },
                    "bit_depth": { "type": "string", "enum": ["16", "24", "32f"] }
                },
                "required": ["output_path"]
            }
        },
        {
            "name": "render_timeline",
            "description": "Render a sample-accurate stereo SFX stem from a list of timed cues (supports at_ms and peak_at_ms cut alignment).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "sheet": { "type": "object", "description": "TimelineSheet JSON object" },
                    "output_path": { "type": "string" },
                    "bit_depth": { "type": "string", "enum": ["16", "24", "32f"] }
                },
                "required": ["sheet", "output_path"]
            }
        }
    ])
}

fn parse_bit_depth(args: &Value) -> Result<BitDepth, String> {
    match args
        .get("bit_depth")
        .and_then(Value::as_str)
        .unwrap_or("24")
    {
        "16" => Ok(BitDepth::Int16),
        "24" => Ok(BitDepth::Int24),
        "32f" => Ok(BitDepth::Float32),
        other => Err(format!(
            "invalid bit_depth '{other}' (expected 16, 24, or 32f)"
        )),
    }
}

fn call_tool(params: &Value) -> Result<Value, String> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing tool name".to_string())?;
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let outcome = match name {
        "list_presets" => tool_list_presets(&args),
        "render_cue" => tool_render_cue(&args),
        "render_timeline" => tool_render_timeline(&args),
        _ => return Err(format!("unknown tool: {name}")),
    };
    match outcome {
        Ok(payload) => Ok(json!({
            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&payload).unwrap_or_default() }]
        })),
        Err(err) => Ok(json!({
            "isError": true,
            "content": [{ "type": "text", "text": err }]
        })),
    }
}

fn tool_list_presets(args: &Value) -> Result<Value, String> {
    let default_dir = crate::default_presets_dir();
    let dir = args
        .get("dir")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .unwrap_or(default_dir);
    let mut entries: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|e| format!("failed to read {}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    entries.sort();
    let items: Vec<Value> = entries
        .into_iter()
        .map(|path| match CuePreset::load_json(&path) {
            Ok(p) => json!({
                "path": path.display().to_string(),
                "name": p.name,
                "description": p.description,
                "duration_ms": p.duration_ms,
                "seed": p.seed
            }),
            Err(err) => json!({ "path": path.display().to_string(), "error": err }),
        })
        .collect();
    Ok(json!({ "presets": items }))
}

fn tool_render_cue(args: &Value) -> Result<Value, String> {
    let output_str = args
        .get("output_path")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing 'output_path'".to_string())?;
    let (label, preset) = if let Some(path) = args.get("preset_path").and_then(Value::as_str) {
        (path.to_string(), CuePreset::load_json(Path::new(path))?)
    } else if let Some(inline) = args.get("preset") {
        let p: CuePreset =
            serde_json::from_value(inline.clone()).map_err(|e| format!("invalid preset: {e}"))?;
        p.validate()?;
        ("<inline>".to_string(), p)
    } else {
        return Err("provide either 'preset_path' or 'preset'".to_string());
    };
    let duration_ms = match (
        args.get("bpm").and_then(Value::as_f64),
        args.get("bars").and_then(Value::as_f64),
    ) {
        (Some(b), Some(n)) if b > 0.0 && n > 0.0 => Some((60_000.0 / b) * 4.0 * n),
        _ => args.get("duration_ms").and_then(Value::as_f64),
    };
    let variations = args
        .get("variations")
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .clamp(1, 32) as u32;
    let sr_u64 = args
        .get("sample_rate")
        .and_then(Value::as_u64)
        .unwrap_or(48_000);
    let sr = u32::try_from(sr_u64).map_err(|_| format!("invalid sample_rate {sr_u64}"))?;
    let base_seed = args
        .get("seed")
        .and_then(Value::as_u64)
        .unwrap_or(preset.seed);
    let bit_depth = parse_bit_depth(args)?;
    let out_base = Path::new(output_str);

    let mut reports = Vec::with_capacity(variations as usize);
    for v in 0..variations {
        let out_path = if variations == 1 {
            out_base.to_path_buf()
        } else {
            let stem = out_base
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("cue");
            let ext = out_base
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("wav");
            out_base.with_file_name(format!("{stem}_v{}.{ext}", v + 1))
        };
        let cur_seed = base_seed.wrapping_add(v as u64 * 1009);
        let (buf, stats) = render_cue(&preset, sr, duration_ms, Some(cur_seed))?;
        write_wav(&out_path, &buf, sr, bit_depth)?;
        reports.push(RenderReport {
            preset: label.clone(),
            preset_name: preset.name.clone(),
            output: out_path.display().to_string(),
            bit_depth: bit_depth.as_label().to_string(),
            sample_rate: stats.sample_rate,
            frames: stats.frames,
            duration_ms: stats.duration_ms,
            peak_offset_ms: stats.peak_offset_ms,
            peak_db: stats.peak_db,
            seed: stats.seed,
        });
    }
    if reports.len() == 1 {
        serde_json::to_value(&reports[0]).map_err(|e| format!("serialize error: {e}"))
    } else {
        serde_json::to_value(&reports).map_err(|e| format!("serialize error: {e}"))
    }
}

fn tool_render_timeline(args: &Value) -> Result<Value, String> {
    let output_str = args
        .get("output_path")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing 'output_path'".to_string())?;
    let sheet_val = args
        .get("sheet")
        .ok_or_else(|| "missing 'sheet'".to_string())?;
    let sheet: TimelineSheet =
        serde_json::from_value(sheet_val.clone()).map_err(|e| format!("invalid sheet: {e}"))?;
    let bit_depth = parse_bit_depth(args)?;
    let (buf, frames) = render_timeline(&sheet)?;
    write_wav(Path::new(output_str), &buf, sheet.sample_rate, bit_depth)?;
    Ok(json!({
        "output": output_str,
        "events": sheet.events.len(),
        "frames": frames,
        "sample_rate": sheet.sample_rate,
        "duration_ms": frames as f64 / sheet.sample_rate as f64 * 1000.0
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_handshake_and_tools() {
        let init = handle_request(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize"}))
            .expect("init response");
        assert_eq!(init["result"]["serverInfo"]["name"], "cuefx");
        let tools = handle_request(&json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}))
            .expect("tools response");
        assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 3);
    }
}
