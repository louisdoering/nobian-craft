//! MCP-Server über stdin/stdout: so greifen KI-Agenten auf das Second Brain zu.
//! Der eingebaute Chat mit lokaler KI benutzt dieselben Werkzeuge.

use crate::brain::{self, Memory, Scope};
use crate::settings::Settings;
use crate::vault::Vault;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;

const INSTRUCTIONS: &str = "Persistent memory of the user. Start with brain_index or brain_search, then brain_read only what you need. Save durable facts with brain_remember (same name updates). Never store secrets.";

const OFF: &str = "The user has turned the Second Brain off in Nobian Craft (Settings > Use Second Brain).";

fn tool(name: &str, description: &str, props: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": { "type": "object", "properties": props, "required": required }
    })
}

pub fn tools() -> Value {
    let s = json!({"type": "string"});
    let n = json!({"type": "integer"});
    let types = json!({"type": "string", "enum": brain::TYPES.map(|t| t.key)});
    json!([
        tool(
            "brain_index",
            "List all memories, one line each (name | summary). Cheapest overview.",
            json!({"type": types}),
            &[]
        ),
        tool(
            "brain_search",
            "Search memories and shared notes. Returns names, summaries and one matching line.",
            json!({"query": s, "limit": n}),
            &["query"]
        ),
        tool(
            "brain_read",
            "Read one memory or note by name. Optional: only one heading section.",
            json!({"name": s, "section": s, "offset": n}),
            &["name"]
        ),
        tool(
            "brain_remember",
            "Save or update a memory. Same name = update. mode append adds text.",
            json!({"name": s, "type": types, "summary": {"type": "string", "description": "one sentence"},
                   "text": {"type": "string", "description": "markdown, may use [[links]]"},
                   "tags": {"type": "string", "description": "comma separated"},
                   "mode": {"type": "string", "enum": ["replace", "append"]}}),
            &["name", "type", "summary", "text"]
        ),
        tool(
            "brain_forget",
            "Move an outdated memory to the trash.",
            json!({"name": s}),
            &["name"]
        ),
    ])
}

/// Führt ein Werkzeug aus und vermerkt den Zugriff.
pub fn call(vault: &mut Vault, scope: &Scope, agent: &str, name: &str, args: &Value) -> Result<String, String> {
    if !scope.settings.brain {
        return Err(OFF.into());
    }
    vault.refresh();
    let text = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or("");
    let number = |key: &str, default: u64| args.get(key).and_then(Value::as_u64).unwrap_or(default) as usize;
    let result = match name {
        "brain_index" => Ok(brain::index_text(vault, Some(text("type")))),
        "brain_search" => Ok(brain::search_text(vault, text("query"), number("limit", 5), scope)),
        "brain_read" => brain::read(vault, text("name"), Some(text("section")), number("offset", 0), scope),
        "brain_remember" => brain::remember(
            vault,
            Memory {
                name: text("name"),
                kind: text("type"),
                summary: text("summary"),
                text: text("text"),
                tags: text("tags"),
                append: text("mode") == "append",
            },
        ),
        "brain_forget" => brain::forget(vault, text("name")),
        other => Err(format!("unknown tool: {other}")),
    };
    let detail = [text("name"), text("query"), text("type")]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or("");
    if result.is_ok() {
        brain::log(vault, agent, name, detail);
    }
    result
}

/// Beantwortet eine Nachricht; `None` bei Benachrichtigungen.
pub fn handle(vault: &mut Vault, scope: &Scope, agent: &mut String, message: &Value) -> Option<Value> {
    let id = message.get("id")?.clone();
    let method = message.get("method").and_then(Value::as_str)?;
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => {
            if let Some(name) = params["clientInfo"]["name"].as_str() {
                *agent = name.to_string();
            }
            Ok(json!({
                "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "nobian-craft", "version": env!("CARGO_PKG_VERSION") },
                "instructions": INSTRUCTIONS
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or("");
            let outcome = call(vault, scope, agent, name, &params["arguments"]);
            let failed = outcome.is_err();
            let text = outcome.unwrap_or_else(|e| e);
            Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": failed }))
        }
        _ => Err(json!({ "code": -32601, "message": "method not found" })),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
    })
}

pub fn serve(root: PathBuf) -> std::io::Result<()> {
    let mut vault = Vault::open(root)?;
    let mut agent = String::from("Agent");
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        // Bei jeder Anfrage neu lesen: Änderungen in den Einstellungen gelten sofort.
        let scope = Scope::new(&Settings::load());
        let response = match serde_json::from_str::<Value>(&line) {
            Ok(message) => handle(&mut vault, &scope, &mut agent, &message),
            Err(_) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "parse error"}})),
        };
        if let Some(response) = response {
            writeln!(stdout, "{response}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}
