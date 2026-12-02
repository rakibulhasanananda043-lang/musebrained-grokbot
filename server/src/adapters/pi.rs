//! Pi coding agent CLI: `pi --mode json`. Sessions are files in the Bot's own
//! session dir. Pi picks the id (its first JSON line); later runs resume it with --session.

use super::{describe, str_of, Adapter, AgentEvent, ModelOption, RunInput};
use serde_json::Value;

pub struct Pi;

impl Adapter for Pi {
    fn bin(&self) -> &'static str {
        "pi"
    }

    fn args(&mut self, input: &RunInput, _out: &mut Vec<AgentEvent>) -> Vec<String> {
        let mut a: Vec<String> = vec![
            "--mode".into(), "json".into(),
            "--session-dir".into(), input.state_dir.join("pi-sessions").display().to_string(),
            "--append-system-prompt".into(), input.system.clone(),
        ];
        if let Some(id) = &input.session_id {
            a.extend(["--session".into(), id.clone()]);
        }
        if let Some(m) = &input.model {
            a.extend(["--model".into(), m.clone()]);
        }
        if let Some(e) = &input.effort {
            a.extend(["--thinking".into(), e.clone()]);
        }
        // A leading "@" would make pi read a file and "-" an option, so pad them.
        let p = &input.prompt;
        a.push(if p.starts_with(['@', '-']) { format!(" {p}") } else { p.clone() });
        a
    }

    fn on_event(&mut self, e: &Value, out: &mut Vec<AgentEvent>) {
        match str_of(e, "type") {
            "session" if !str_of(e, "id").is_empty() => out.push(AgentEvent::Session(str_of(e, "id").into())),
            "message_update" => {
                let m = &e["assistantMessageEvent"];
                if str_of(m, "type") == "text_delta" {
                    out.push(AgentEvent::TextDelta(str_of(m, "delta").into()));
                }
            }
            "message_end" if str_of(&e["message"], "role") == "assistant" => {
                let msg = &e["message"];
                for c in msg["content"].as_array().into_iter().flatten() {
                    if str_of(c, "type") == "text" && !str_of(c, "text").trim().is_empty() {
                        out.push(AgentEvent::Text(str_of(c, "text").into()));
                    }
                }
                if str_of(msg, "stopReason") == "error" {
                    out.push(AgentEvent::Error(msg["errorMessage"].as_str().unwrap_or("Pi failed").into()));
                }
            }
            "tool_execution_start" => {
                out.push(AgentEvent::Tool { name: str_of(e, "toolName").into(), detail: describe(&e["args"]) })
            }
            _ => {}
        }
    }

    /// From `pi --list-models`: models with credentials set up. Columns:
    /// provider, model, context, max-out, thinking (yes/no), images.
    fn models(&self) -> Vec<ModelOption> {
        let efforts: Vec<String> = ["off", "minimal", "low", "medium", "high", "xhigh", "max"].map(String::from).into();
        // Newer pi versions print the table to stderr; older ones to stdout.
        let listed = std::process::Command::new("pi")
            .arg("--list-models")
            .stdin(std::process::Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(if o.stdout.is_empty() { &o.stderr } else { &o.stdout }).into_owned())
            .unwrap_or_default();
        listed
            .lines()
            .filter(|l| l.starts_with(|c: char| c.is_ascii_alphanumeric()))
            .skip(1)
            .filter_map(|l| {
                let c: Vec<&str> = l.split_whitespace().collect();
                let id = format!("{}/{}", c.first()?, c.get(1)?);
                let thinks = c.get(4) == Some(&"yes");
                Some(ModelOption { label: id.clone(), id, efforts: if thinks { efforts.clone() } else { vec![] }, aliases: vec![] })
            })
            .collect()
    }
}
