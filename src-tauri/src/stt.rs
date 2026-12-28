use crate::agent::Cancel;
use crate::paths::{self, Paths};
use serde_json::json;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStderr, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static RUNNING: AtomicU64 = AtomicU64::new(0);

pub fn kill_running() {
    let pid = RUNNING.swap(0, Ordering::SeqCst);
    if pid != 0 {
        crate::agent::kill_pid(pid as u32);
    }
}

fn forget_pid(pid: u32) {
    let _ = RUNNING.compare_exchange(pid as u64, 0, Ordering::SeqCst, Ordering::SeqCst);
}

struct Pipe {
    child: Child,
    stdin: ChildStdin,
    stderr: BufReader<ChildStderr>,
}

pub struct Stt {
    pipe: Option<Pipe>,
}

impl Default for Stt {
    fn default() -> Self {
        Self { pipe: None }
    }
}

impl Drop for Stt {
    fn drop(&mut self) {
        if let Some(pipe) = self.pipe.as_mut() {
            let pid = pipe.child.id();
            crate::agent::kill_pid(pid);
            let _ = pipe.child.wait();
            forget_pid(pid);
        }
    }
}

impl Stt {
    pub fn ensure(&mut self, paths: &Paths, cancel: Option<&Cancel>) -> Result<(), String> {
        if let Some(pipe) = self.pipe.as_mut() {
            if pipe.child.try_wait().ok().flatten().is_none() {
                return Ok(());
            }
            forget_pid(pipe.child.id());
        }
        self.pipe = None;
        let script = paths::sidecar_script();
        if !script.is_file() {
            return Err("音声認識スクリプトがありません".into());
        }
        let mut command = Command::new("node");
        command
            .arg(&script)
            .current_dir(paths::runtime_root())
            .env("BUDDY_MODEL_CACHE", &paths.models)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        paths::prepare(&mut command);
        command.env_remove("NODE_OPTIONS");
        let mut child = command.spawn().map_err(|_| {
            "Node.js が見つかりません。fnm で LTS を入れて、そのターミナルから起動してください".to_string()
        })?;
        let stdin = child.stdin.take().ok_or("音声認識の入力を開けません")?;
        let stderr = child.stderr.take().ok_or("音声認識の出力を開けません")?;
        let pid = child.id();
        self.pipe = Some(Pipe {
            child,
            stdin,
            stderr: BufReader::new(stderr),
        });
        RUNNING.store(pid as u64, Ordering::SeqCst);
        if cancel.is_some_and(Cancel::is_cancelled) {
            kill_running();
        }
        let ready = self.read_message()?;
        if ready.get("type").and_then(|value| value.as_str()) != Some("ready") {
            forget_pid(pid);
            self.pipe = None;
            let message = ready
                .get("message")
                .and_then(|value| value.as_str())
                .unwrap_or("音声認識の準備に失敗しました");
            return Err(message.to_string());
        }
        Ok(())
    }

    pub fn transcribe(&mut self, paths: &Paths, wav: &std::path::Path, cancel: &Cancel) -> Result<String, String> {
        if !cancel.is_cancelled() {
            self.ensure(paths, Some(cancel))?;
        }
        if cancel.is_cancelled() {
            return Err("止めました".into());
        }
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let line = json!({ "id": id, "wav": wav.to_string_lossy() }).to_string();
        {
            let pipe = self.pipe.as_mut().ok_or("音声認識が起動していません")?;
            pipe.stdin
                .write_all(line.as_bytes())
                .and_then(|_| pipe.stdin.write_all(b"\n"))
                .and_then(|_| pipe.stdin.flush())
                .map_err(|err| format!("音声認識へ渡せません: {err}"))?;
        }
        loop {
            let message = self.read_message()?;
            if message.get("id").and_then(|value| value.as_u64()) != Some(id) {
                continue;
            }
            if message.get("type").and_then(|value| value.as_str()) == Some("error") {
                let detail = message
                    .get("message")
                    .and_then(|value| value.as_str())
                    .unwrap_or("音声認識に失敗しました");
                return Err(detail.to_string());
            }
            let text = message
                .get("text")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            return Ok(text);
        }
    }

    fn read_message(&mut self) -> Result<serde_json::Value, String> {
        loop {
            let Some(pipe) = self.pipe.as_mut() else {
                return Err("音声認識の出力がありません".into());
            };
            let mut line = String::new();
            let read = pipe
                .stderr
                .read_line(&mut line)
                .map_err(|err| format!("音声認識からの応答を読めません: {err}"))?;
            if read == 0 {
                break;
            }
            let Some(payload) = line.trim().strip_prefix("BUDDY ") else {
                continue;
            };
            return serde_json::from_str(payload).map_err(|_| "音声認識の応答が壊れています".to_string());
        }
        if let Some(pipe) = self.pipe.as_ref() {
            forget_pid(pipe.child.id());
        }
        self.pipe = None;
        Err("音声認識が終了しました".into())
    }
}
