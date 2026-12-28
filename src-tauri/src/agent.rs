use crate::paths;
use crate::speech;
use crate::tts::Speaker;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Cancel {
    flag: Arc<AtomicBool>,
}

impl Cancel {
    pub fn new() -> Self {
        Self {
            flag: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    pub fn same_as(&self, other: &Cancel) -> bool {
        Arc::ptr_eq(&self.flag, &other.flag)
    }
}

pub fn locate() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join("agent.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
    for candidate in [
        home.join(".grok").join("bin").join("agent.exe"),
        home.join(".grok").join("bin").join("grok.exe"),
        home.join(".local").join("bin").join("agent.exe"),
        home.join("AppData")
            .join("Local")
            .join("cursor-agent")
            .join("agent.exe"),
    ] {
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn resolve_model(
    program: &Path,
    cancel: &Cancel,
    on_pid: &mut dyn FnMut(u32),
) -> Result<String, String> {
    let mut command = Command::new(program);
    command
        .arg("--list-models")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    paths::prepare(&mut command);
    let mut child = command
        .spawn()
        .map_err(|err| format!("Cursor CLI のモデル一覧を取得できません: {err}"))?;
    on_pid(child.id());
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let stdout_text = thread::spawn(move || read_pipe(stdout));
    let stderr_text = thread::spawn(move || read_pipe(stderr));
    let status = wait_timeout(&mut child, Duration::from_secs(30), Some(cancel));
    let text = format!(
        "{}\n{}",
        stdout_text.join().unwrap_or_default(),
        stderr_text.join().unwrap_or_default()
    );
    let status = status.map_err(|err| match err {
        WaitError::Cancelled => "止めました".to_string(),
        WaitError::Timeout => "Cursor CLI のモデル一覧が時間内に終わりませんでした".to_string(),
        WaitError::Io(err) => format!("Cursor CLI のモデル一覧を取得できません: {err}"),
    })?;
    if !status.success() && speech::model_ids(&text).is_empty() {
        return Err("Cursor CLI のモデル一覧を取得できません".into());
    }
    speech::choose_model(&speech::model_ids(&text))
        .ok_or_else(|| "Grok 4.7 を Cursor CLI のモデル一覧から見つけられません".to_string())
}

fn read_pipe(pipe: Option<impl Read>) -> String {
    let Some(pipe) = pipe else {
        return String::new();
    };
    let mut text = String::new();
    let _ = BufReader::new(pipe).read_to_string(&mut text);
    text
}

pub enum WaitError {
    Cancelled,
    Timeout,
    Io(std::io::Error),
}

pub fn wait_timeout(
    child: &mut std::process::Child,
    timeout: Duration,
    cancel: Option<&Cancel>,
) -> Result<std::process::ExitStatus, WaitError> {
    let started = Instant::now();
    let error = loop {
        if cancel.is_some_and(Cancel::is_cancelled) {
            break WaitError::Cancelled;
        }
        if started.elapsed() > timeout {
            break WaitError::Timeout;
        }
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => thread::sleep(Duration::from_millis(50)),
            Err(err) => break WaitError::Io(err),
        }
    };
    stop_child(child);
    Err(error)
}

pub fn converse(
    program: &Path,
    model: &str,
    sandbox: &Path,
    prompt: &str,
    session_id: &str,
    script: &Path,
    volume: f32,
    cancel_flag: &Path,
    cancel: &Cancel,
    on_pid: &mut dyn FnMut(bool, u32),
) -> Result<String, String> {
    let _ = std::fs::remove_file(cancel_flag);
    let mut command = Command::new(program);
    command
        .arg("-p")
        .arg("--mode")
        .arg("ask")
        .arg("--model")
        .arg(model)
        .arg("--workspace")
        .arg(sandbox)
        .arg("--output-format")
        .arg("stream-json")
        .arg("--stream-partial-output")
        .arg("--trust")
        .args([
            "--disable-web-search",
            "--no-subagents",
            "--no-memory",
            "--no-plan",
            "--max-turns",
            "1",
            "--session-id",
            session_id,
        ]);
    for tool in ["Bash", "Edit", "Read", "Grep", "MCPTool", "WebFetch", "WebSearch"] {
        command.args(["--deny", tool]);
    }
    command
        .arg(prompt)
        .current_dir(sandbox)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    paths::prepare(&mut command);
    let mut child = command
        .spawn()
        .map_err(|err| format!("Cursor CLI を起動できません: {err}"))?;
    on_pid(true, child.id());
    let stderr = child.stderr.take();
    let stderr_text = thread::spawn(move || {
        let Some(stderr) = stderr else {
            return String::new();
        };
        let mut text = String::new();
        let _ = BufReader::new(stderr).read_to_string(&mut text);
        text
    });
    let stdout = match child.stdout.take() {
        Some(stdout) => stdout,
        None => {
            stop_child(&mut child);
            return Err("Cursor CLI の出力を開けません".into());
        }
    };
    let mut speaker = match Speaker::start(script, volume, cancel_flag) {
        Ok(speaker) => speaker,
        Err(err) => {
            stop_child(&mut child);
            return Err(err);
        }
    };
    on_pid(false, speaker.id());
    let mut spoken = Vec::new();
    let mut buffer = String::new();
    let mut count = 0;
    for line in BufReader::new(stdout).lines() {
        if cancel.is_cancelled() {
            break;
        }
        let line = match line {
            Ok(line) => line,
            Err(err) => {
                stop_child(&mut child);
                return Err(err.to_string());
            }
        };
        let Ok(event) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if event_type(&event) == Some("tool_call") {
            stop_child(&mut child);
            return Err("応答の途中でツールが使われたため止めました".into());
        }
        if count >= 4 {
            continue;
        }
        if let Some(delta) = delta_from_event(&event) {
            for sentence in speech::push_delta(&mut buffer, &delta) {
                if count >= 4 {
                    break;
                }
                if let Err(err) = speaker.say(&sentence) {
                    stop_child(&mut child);
                    return Err(err);
                }
                spoken.push(sentence);
                count += 1;
            }
        } else if spoken.is_empty() && buffer.trim().is_empty() {
            if let Some(result) = final_result(&event) {
                let cleaned = speech::clean_speech(&result);
                if !cleaned.is_empty() {
                    if let Err(err) = speaker.say(&cleaned) {
                        stop_child(&mut child);
                        return Err(err);
                    }
                    spoken.push(cleaned);
                    count += 1;
                }
            }
        }
    }
    if !cancel.is_cancelled() {
        if let Some(rest) = speech::flush_pending(&mut buffer) {
            if count < 4 {
                if let Err(err) = speaker.say(&rest) {
                    stop_child(&mut child);
                    return Err(err);
                }
                spoken.push(rest);
            }
        }
    }
    if cancel.is_cancelled() {
        let _ = std::fs::write(cancel_flag, b"1");
        kill_pid(child.id());
    }
    let status = match child.wait() {
        Ok(status) => status,
        Err(err) => {
            kill_pid(child.id());
            return Err(err.to_string());
        }
    };
    let errors = stderr_text.join().unwrap_or_default();
    if cancel.is_cancelled() {
        let _ = speaker.finish();
        return Ok(spoken.join(""));
    }
    speaker.finish()?;
    if spoken.is_empty() {
        if !status.success() {
            let detail = clip(&errors);
            if detail.is_empty() {
                return Err("応答を得られませんでした".into());
            }
            return Err(detail);
        }
        return Err("応答が空でした".into());
    }
    Ok(spoken.join(""))
}

fn stop_child(child: &mut std::process::Child) {
    kill_pid(child.id());
    let _ = child.wait();
}

pub fn kill_pid(pid: u32) {
    let mut command = Command::new("taskkill");
    command
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    paths::prepare(&mut command);
    let _ = command.status();
}

fn event_type(value: &Value) -> Option<&str> {
    value.get("type")?.as_str()
}

fn delta_from_event(value: &Value) -> Option<String> {
    if event_type(value)? != "assistant" {
        return None;
    }
    if value.get("timestamp_ms").is_none() || value.get("model_call_id").is_some() {
        return None;
    }
    text_of(value)
}

fn final_result(value: &Value) -> Option<String> {
    if event_type(value)? != "result" {
        return None;
    }
    value.get("result")?.as_str().map(str::to_string)
}

fn text_of(value: &Value) -> Option<String> {
    let content = value.pointer("/message/content")?.as_array()?;
    let mut text = String::new();
    for part in content {
        if part.get("type").and_then(|kind| kind.as_str()) == Some("text") {
            if let Some(piece) = part.get("text").and_then(|piece| piece.as_str()) {
                text.push_str(piece);
            }
        }
    }
    if text.is_empty() { None } else { Some(text) }
}

fn clip(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delta_from_line(line: &str) -> Option<String> {
        delta_from_event(&serde_json::from_str(line).unwrap())
    }

    #[test]
    fn keeps_only_fresh_stream_deltas() {
        let fresh = r#"{"type":"assistant","timestamp_ms":1,"message":{"content":[{"type":"text","text":"こんにちは。"}]}}"#;
        assert_eq!(delta_from_line(fresh).as_deref(), Some("こんにちは。"));
        let duplicate = r#"{"type":"assistant","timestamp_ms":1,"model_call_id":"x","message":{"content":[{"type":"text","text":"こんにちは。"}]}}"#;
        assert_eq!(delta_from_line(duplicate), None);
        let flush = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"こんにちは。"}]}}"#;
        assert_eq!(delta_from_line(flush), None);
    }

    #[test]
    fn reads_the_event_type() {
        let event = serde_json::json!({ "type": "result", "result": "tool_call" });
        assert_eq!(event_type(&event), Some("result"));
        assert_eq!(final_result(&event).as_deref(), Some("tool_call"));
    }
}
