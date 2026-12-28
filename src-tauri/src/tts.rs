use crate::paths;
use std::io::Write;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};

pub struct Speaker {
    child: Child,
    stdin: Option<ChildStdin>,
    finished: bool,
}

impl Speaker {
    pub fn start(script: &Path, volume: f32, cancel_flag: &Path) -> Result<Self, String> {
        let percent = (volume.clamp(0.0, 1.0) * 100.0).round() as u8;
        let mut command = Command::new("powershell.exe");
        command
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(script)
            .env("BUDDY_TTS_VOLUME", percent.to_string())
            .env("BUDDY_TTS_CANCEL", cancel_flag)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        paths::prepare(&mut command);
        let mut child = command
            .spawn()
            .map_err(|err| format!("音声合成を起動できません: {err}"))?;
        let stdin = child.stdin.take().ok_or("音声合成の入力を開けません")?;
        Ok(Self {
            child,
            stdin: Some(stdin),
            finished: false,
        })
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    pub fn say(&mut self, line: &str) -> Result<(), String> {
        let spoken = line.replace(['\r', '\n'], " ");
        let stdin = self.stdin.as_mut().ok_or("音声合成は終了しています")?;
        writeln!(stdin, "{spoken}").map_err(|err| format!("読み上げへ渡せません: {err}"))?;
        stdin.flush().map_err(|err| err.to_string())
    }

    pub fn finish(mut self) -> Result<(), String> {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = writeln!(stdin, "<<<END>>>");
            let _ = stdin.flush();
        }
        let status = self.child.wait().map_err(|err| err.to_string())?;
        self.finished = true;
        if status.success() {
            Ok(())
        } else {
            Err("音声合成に失敗しました".into())
        }
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        if !self.finished {
            crate::agent::kill_pid(self.child.id());
            let _ = self.child.wait();
        }
    }
}
