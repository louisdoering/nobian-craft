//! Chat mit einem lokalen Modell über Ollama. Das Modell bekommt dieselben fünf Werkzeuge
//! wie verbundene Agenten. Alles läuft in einem eigenen Faden, die Oberfläche bleibt flüssig.

use crate::brain::{self, Scope};
use crate::i18n::{self, Lang, t};
use crate::mcp;
use crate::vault::Vault;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const MAX_ROUNDS: usize = 8;

pub enum Event {
    Models(Vec<String>),
    Offline,
    Text(String),
    Tool {
        name: String,
        detail: String,
    },
    NoTools,
    Error(String),
    /// Ende einer Antwort mit dem Gesprächsverlauf.
    Done(Vec<Value>),
}

/// Laufende Anfrage, die man abbrechen kann.
pub struct Running {
    pub events: Receiver<Event>,
    stop: Arc<AtomicBool>,
    stream: Arc<Mutex<Option<TcpStream>>>,
}

impl Running {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Ok(stream) = self.stream.lock()
            && let Some(s) = stream.as_ref()
        {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}

struct Response {
    status: u16,
    body: BufReader<TcpStream>,
}

/// Kleine HTTP-Anfrage ohne Zusatzbibliothek. HTTP/1.0: die Antwort endet mit der Verbindung.
fn request(address: &str, method: &str, path: &str, body: &str, wait: Duration) -> Result<Response, String> {
    let address = address.trim().trim_start_matches("http://").trim_end_matches('/');
    let socket = address
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or_else(|| t().err_no_answer.to_string())?;
    let mut stream = TcpStream::connect_timeout(&socket, Duration::from_secs(2)).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(wait)).map_err(|e| e.to_string())?;
    let head = format!(
        "{method} {path} HTTP/1.0\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream
        .write_all(head.as_bytes())
        .and_then(|_| stream.write_all(body.as_bytes()))
        .map_err(|e| e.to_string())?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    let status = line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| t().err_no_answer.to_string())?;
    loop {
        line.clear();
        if reader.read_line(&mut line).map_err(|e| e.to_string())? == 0 || line.trim().is_empty() {
            break;
        }
    }
    Ok(Response { status, body: reader })
}

pub fn models(address: &str) -> Result<Vec<String>, String> {
    let mut response = request(address, "GET", "/api/tags", "", Duration::from_secs(5))?;
    let mut text = String::new();
    response.body.read_to_string(&mut text).map_err(|e| e.to_string())?;
    let value: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok(value["models"]
        .as_array()
        .map(|m| {
            m.iter()
                .filter_map(|m| m["name"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default())
}

/// Fragt die Modelle im Hintergrund ab.
pub fn list(address: String, wake: impl Fn() + Send + 'static) -> Receiver<Event> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(models(&address).map_or(Event::Offline, Event::Models));
        wake();
    });
    rx
}

pub struct Question {
    pub address: String,
    pub model: String,
    pub root: PathBuf,
    pub scope: Scope,
    pub language: Lang,
    /// Bisheriger Verlauf ohne Systemtext, inklusive der neuen Frage.
    pub history: Vec<Value>,
}

fn system_prompt(vault: &Vault, q: &Question) -> String {
    let language = match q.language {
        Lang::En => "English",
        Lang::De => "German",
        Lang::Fr => "French",
        Lang::Zh => "Simplified Chinese",
    };
    let today = chrono::Local::now().format("%Y-%m-%d");
    let mut text = format!(
        "You are the assistant inside Nobian Craft, the user's notes app. Today is {today}. \
         Answer in {language} unless the user writes in another language. Be brief."
    );
    if q.scope.settings.brain {
        text.push_str(
            " Look things up with the brain tools before saying you don't know. \
             Use brain_remember when the user asks you to remember something.\n\nMemory index:\n",
        );
        text.push_str(&brain::index_text(vault, None));
    }
    text
}

fn tool_list() -> Value {
    mcp::tools()
        .as_array()
        .map(|tools| {
            tools
                .iter()
                .map(|tool| {
                    json!({"type": "function", "function": {
                        "name": tool["name"], "description": tool["description"], "parameters": tool["inputSchema"]
                    }})
                })
                .collect()
        })
        .unwrap_or(Value::Null)
}

pub fn ask(question: Question, wake: impl Fn() + Send + 'static) -> Running {
    let (tx, events) = channel();
    let stop = Arc::new(AtomicBool::new(false));
    let stream = Arc::new(Mutex::new(None));
    let (stop2, stream2) = (stop.clone(), stream.clone());
    std::thread::spawn(move || {
        i18n::set(question.language);
        let history = converse(question, &tx, &wake, &stop2, &stream2);
        let _ = tx.send(Event::Done(history));
        wake();
    });
    Running { events, stop, stream }
}

fn converse(
    q: Question,
    tx: &Sender<Event>,
    wake: &impl Fn(),
    stop: &AtomicBool,
    slot: &Mutex<Option<TcpStream>>,
) -> Vec<Value> {
    let send = |e: Event| {
        let _ = tx.send(e);
        wake();
    };
    let mut history = q.history.clone();
    let mut vault = match Vault::open(q.root.clone()) {
        Ok(v) => v,
        Err(e) => {
            send(Event::Error(e.to_string()));
            return history;
        }
    };
    let system = json!({"role": "system", "content": system_prompt(&vault, &q)});
    let mut use_tools = q.scope.settings.brain;
    let mut rounds = 0;
    while rounds < MAX_ROUNDS && !stop.load(Ordering::Relaxed) {
        let mut messages = vec![system.clone()];
        messages.extend(history.iter().cloned());
        let mut body = json!({"model": q.model, "messages": messages, "stream": true});
        if use_tools {
            body["tools"] = tool_list();
        }
        let response = request(
            &q.address,
            "POST",
            "/api/chat",
            &body.to_string(),
            Duration::from_secs(600),
        );
        let mut response = match response {
            Ok(r) => r,
            Err(e) => {
                send(Event::Error(e));
                break;
            }
        };
        if let (Ok(clone), Ok(mut s)) = (response.body.get_ref().try_clone(), slot.lock()) {
            *s = Some(clone);
        }
        if response.status != 200 {
            let mut text = String::new();
            let _ = response.body.read_to_string(&mut text);
            if use_tools && text.contains("does not support tools") {
                use_tools = false;
                send(Event::NoTools);
                continue;
            }
            let error = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| v["error"].as_str().map(str::to_string))
                .unwrap_or(text);
            send(Event::Error(error));
            break;
        }
        rounds += 1;
        let mut answer = String::new();
        let mut calls: Vec<Value> = Vec::new();
        for line in response.body.lines() {
            let Ok(line) = line else { break };
            let Ok(value) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if let Some(error) = value["error"].as_str() {
                send(Event::Error(error.to_string()));
                return history;
            }
            if let Some(text) = value["message"]["content"].as_str().filter(|t| !t.is_empty()) {
                answer.push_str(text);
                send(Event::Text(text.to_string()));
            }
            if let Some(more) = value["message"]["tool_calls"].as_array() {
                calls.extend(more.iter().cloned());
            }
            if value["done"] == true || stop.load(Ordering::Relaxed) {
                break;
            }
        }
        let mut message = json!({"role": "assistant", "content": answer});
        if calls.is_empty() || stop.load(Ordering::Relaxed) {
            history.push(message);
            break;
        }
        message["tool_calls"] = Value::Array(calls.clone());
        history.push(message);
        for call in calls {
            let name = call["function"]["name"].as_str().unwrap_or("").to_string();
            let arguments = match &call["function"]["arguments"] {
                Value::String(text) => serde_json::from_str(text).unwrap_or(Value::Null),
                other => other.clone(),
            };
            let detail = ["name", "query", "type"]
                .iter()
                .find_map(|k| arguments[*k].as_str())
                .unwrap_or("")
                .to_string();
            let agent = format!("Nobian Craft chat ({})", q.model);
            let result = mcp::call(&mut vault, &q.scope, &agent, &name, &arguments).unwrap_or_else(|e| e);
            send(Event::Tool {
                name: name.clone(),
                detail,
            });
            history.push(json!({"role": "tool", "tool_name": name, "content": result}));
        }
    }
    history
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// Spielt Ollama: beantwortet jede Anfrage mit dem nächsten vorbereiteten Inhalt.
    fn fake(answers: Vec<(u16, String)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let handle = std::thread::spawn(move || {
            let mut bodies = Vec::new();
            for (status, answer) in answers {
                let (stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream);
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if let Some(n) = line.strip_prefix("Content-Length: ") {
                        length = n.trim().parse().unwrap();
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                bodies.push(String::from_utf8(body).unwrap());
                write!(reader.get_mut(), "HTTP/1.0 {status} X\r\n\r\n{answer}").unwrap();
            }
            bodies
        });
        (address, handle)
    }

    #[test]
    fn model_saves_a_memory_through_tools() {
        let root = std::env::temp_dir().join(format!("nobian-craft-chat-{}", std::process::id()));
        let call = json!({"message": {"content": "", "tool_calls": [{"function": {"name": "brain_remember",
            "arguments": {"name": "Tea", "type": "preference", "summary": "Likes green tea", "text": "Green."}}}]},
            "done": true});
        let words =
            "{\"message\":{\"content\":\"Noted\"},\"done\":false}\n{\"message\":{\"content\":\".\"},\"done\":true}\n";
        let (address, server) = fake(vec![
            (400, r#"{"error":"x does not support tools"}"#.into()),
            (200, words.to_string()),
            (200, format!("{call}\n")),
            (200, words.into()),
        ]);
        let question = |history| Question {
            address: address.clone(),
            model: "m".into(),
            root: root.clone(),
            scope: Scope::default(),
            language: Lang::Fr,
            history,
        };
        let run = |q| {
            let running = ask(q, || {});
            let mut text = String::new();
            let mut no_tools = false;
            let mut used = Vec::new();
            loop {
                match running.events.recv_timeout(Duration::from_secs(10)).unwrap() {
                    Event::Text(t) => text.push_str(&t),
                    Event::NoTools => no_tools = true,
                    Event::Tool { name, .. } => used.push(name),
                    Event::Error(e) => panic!("{e}"),
                    Event::Done(history) => return (text, no_tools, used, history),
                    _ => {}
                }
            }
        };
        let hello = vec![json!({"role": "user", "content": "hi"})];
        let (text, no_tools, _, _) = run(question(hello.clone()));
        assert!(no_tools && text == "Noted.");
        let (text, no_tools, used, history) = run(question(hello));
        assert!(!no_tools && text == "Noted.");
        assert_eq!(used, ["brain_remember"]);
        assert_eq!(history.len(), 4, "question, call, result, answer");
        let bodies = server.join().unwrap();
        assert!(bodies[0].contains("\"tools\"") && !bodies[1].contains("\"tools\""));
        assert!(bodies[0].contains("Answer in French"));
        assert!(bodies[3].contains("saved: Tea"));
        assert!(root.join("Second Brain/Preferences/Tea.md").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
