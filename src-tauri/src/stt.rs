use crate::paths::{self, Paths};
use serde_json::json;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStderr, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub struct Stt {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    stderr: Option<BufReader<ChildStderr>>,
    ready: bool,
}

impl Default for Stt {
    fn default() -> Self {
        Self {
            child: None,
            stdin: None,
            stderr: None,
            ready: false,
        }
    }
}

impl Stt {
    pub fn ensure(&mut self, paths: &Paths) -> Result<(), String> {
        if self.ready && self.child.as_mut().and_then(|child| child.try_wait().ok()).flatten().is_none() {
            return Ok(());
        }
        self.ready = false;
        let script = paths::sidecar_script();
        if !script.is_file() {
            return Err("音声認識スクリプトがありません".into());
        }
        let mut command = Command::new("node");
        command
            .arg(&script)
            .current_dir(paths::repo_root())
            .env("BUDDY_MODEL_CACHE", &paths.models)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        paths::hide(&mut command);
        let mut child = command.spawn().map_err(|_| {
            "Node.js が見つかりません。fnm で LTS を入れて、そのターミナルから起動してください".to_string()
        })?;
        let stdin = child.stdin.take().ok_or("音声認識の入力を開けません")?;
        let stderr = child.stderr.take().ok_or("音声認識の出力を開けません")?;
        self.child = Some(child);
        self.stdin = Some(stdin);
        self.stderr = Some(BufReader::new(stderr));
        let ready = self.read_message()?;
        if ready.get("type").and_then(|value| value.as_str()) != Some("ready") {
            let message = ready
                .get("message")
                .and_then(|value| value.as_str())
                .unwrap_or("音声認識の準備に失敗しました");
            return Err(message.to_string());
        }
        self.ready = true;
        Ok(())
    }

    pub fn transcribe(&mut self, paths: &Paths, wav: &std::path::Path) -> Result<String, String> {
        self.ensure(paths)?;
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let line = json!({ "id": id, "wav": wav.to_string_lossy() }).to_string();
        let stdin = self.stdin.as_mut().ok_or("音声認識が起動していません")?;
        stdin
            .write_all(line.as_bytes())
            .and_then(|_| stdin.write_all(b"\n"))
            .and_then(|_| stdin.flush())
            .map_err(|err| format!("音声認識へ渡せません: {err}"))?;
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
        let stderr = self.stderr.as_mut().ok_or("音声認識の出力がありません")?;
        loop {
            let mut line = String::new();
            let read = stderr
                .read_line(&mut line)
                .map_err(|err| format!("音声認識からの応答を読めません: {err}"))?;
            if read == 0 {
                self.ready = false;
                return Err("音声認識が終了しました".into());
            }
            let Some(payload) = line.trim().strip_prefix("BUDDY ") else {
                continue;
            };
            return serde_json::from_str(payload).map_err(|_| "音声認識の応答が壊れています".to_string());
        }
    }
}
