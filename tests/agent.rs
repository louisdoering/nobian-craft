//! Spielt einen KI-Agenten durch, der sich über MCP mit dem Programm verbindet.

use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn agent_remembers_and_finds() {
    let vault = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("agent-{}", std::process::id()));
    let call = |id: u32, name: &str, arguments: Value| json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": arguments}});
    let requests = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
               "params": {"protocolVersion": "2025-06-18", "clientInfo": {"name": "Test-Agent"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        call(
            3,
            "brain_remember",
            json!({"name": "Lieblingsfarbe", "type": "preference",
             "summary": "Mag Blau als Akzentfarbe", "text": "Für Entwürfe Blau verwenden."}),
        ),
        call(4, "brain_index", json!({})),
        call(5, "brain_search", json!({"query": "blau"})),
        call(6, "brain_read", json!({"name": "Lieblingsfarbe"})),
        call(7, "brain_read", json!({"name": "../../../etc/hosts"})),
    ];
    let mut child = Command::new(env!("CARGO_BIN_EXE_nobian-craft"))
        .args(["mcp", "--vault"])
        .arg(&vault)
        // Eigene Einstellungen bleiben außen vor.
        .env("HOME", vault.with_extension("home"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for r in &requests {
        writeln!(stdin, "{r}").unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    let replies: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(replies.len(), 7, "die Benachrichtigung bekommt keine Antwort");

    let tools = &replies[1]["result"]["tools"];
    assert_eq!(tools.as_array().unwrap().len(), 5);
    println!("Werkzeugliste: {} Zeichen", tools.to_string().len());
    for reply in &replies[2..] {
        let text = reply["result"]["content"][0]["text"].as_str().unwrap();
        println!("--- {} (Fehler: {})\n{text}", reply["id"], reply["result"]["isError"]);
    }
    let text = |i: usize| replies[i]["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(text(3).contains("- Lieblingsfarbe | Mag Blau als Akzentfarbe"));
    assert!(text(4).contains("Lieblingsfarbe"));
    assert!(text(5).contains("Blau verwenden"));
    assert_eq!(replies[6]["result"]["isError"], true);
    assert!(
        std::fs::read_to_string(vault.join(".nobian-craft/agent-log.jsonl"))
            .unwrap()
            .contains("Test-Agent")
    );
    std::fs::remove_dir_all(vault).unwrap();
}
