use crate::agent;
use crate::paths::{self, Paths};
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;
use uuid::Uuid;

static ACTIVE: Mutex<usize> = Mutex::new(0);

const HISTORY_MISSING: &str =
    "CLI のプロンプト履歴を確認できませんでした。CLI の更新で保存場所が変わり、会話が残っている可能性があります";
const HISTORY_FAILED: &str = "CLI のプロンプト履歴を削除できませんでした。次回の起動時に再試行します";

pub struct Pending {
    id: String,
    dir: PathBuf,
    program: PathBuf,
    sandbox: PathBuf,
    cleared: Option<bool>,
}

impl Pending {
    pub fn begin(paths: &Paths, program: &Path) -> Result<Self, String> {
        let id = Uuid::new_v4().to_string();
        fs::create_dir_all(&paths.sessions)
            .and_then(|_| fs::write(paths.sessions.join(&id), b""))
            .map_err(|err| format!("会話の削除予定を記録できません: {err}"))?;
        *ACTIVE.lock().expect("sessions") += 1;
        Ok(Self {
            id,
            dir: paths.sessions.clone(),
            program: program.to_path_buf(),
            sandbox: paths.sandbox.clone(),
            cleared: None,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn finish(mut self, responded: bool) -> &'static str {
        let released = release_history(&self.sandbox, &self.id);
        self.cleared = Some(released.is_ok());
        match released {
            Err(_) => HISTORY_FAILED,
            Ok(false) if responded => HISTORY_MISSING,
            Ok(_) => "",
        }
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        let id = std::mem::take(&mut self.id);
        let dir = std::mem::take(&mut self.dir);
        let program = std::mem::take(&mut self.program);
        let sandbox = std::mem::take(&mut self.sandbox);
        let cleared = self
            .cleared
            .unwrap_or_else(|| release_history(&sandbox, &id).is_ok());
        thread::spawn(move || remove(&program, &sandbox, &dir, &id, cleared));
    }
}

pub fn cleanup(paths: &Paths) {
    let cleared = history_files(&paths.sandbox).and_then(clear).is_ok();
    let found = leftovers(&paths.sessions);
    if found.is_empty() {
        return;
    }
    let dir = paths.sessions.clone();
    let sandbox = paths.sandbox.clone();
    thread::spawn(move || {
        let Some(program) = agent::locate() else {
            return;
        };
        for id in found {
            remove(&program, &sandbox, &dir, &id, cleared);
        }
    });
}

fn leftovers(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().into_string().ok()?;
            (Uuid::try_parse(&id).ok()?.to_string() == id).then_some(id)
        })
        .collect()
}

fn remove(program: &Path, sandbox: &Path, dir: &Path, id: &str, cleared: bool) {
    let mut command = Command::new(program);
    command
        .arg("--cwd")
        .arg(sandbox)
        .args(["sessions", "delete", id])
        .current_dir(sandbox)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    paths::prepare(&mut command);
    let Ok(mut child) = command.spawn() else {
        return;
    };
    if agent::wait_timeout(&mut child, Duration::from_secs(30), None).is_ok_and(|status| status.success())
        && cleared
    {
        let _ = fs::remove_file(dir.join(id));
    }
}

fn release_history(sandbox: &Path, id: &str) -> io::Result<bool> {
    let mut active = ACTIVE.lock().expect("sessions");
    *active -= 1;
    release_history_in(&history_root(sandbox)?, sandbox, id, *active == 0)
}

fn release_history_in(root: &Path, sandbox: &Path, id: &str, last: bool) -> io::Result<bool> {
    let files = history_files_in(root, sandbox)?;
    let recorded = files.iter().any(|file| records(file, id));
    if last {
        clear(files)?;
    }
    Ok(recorded)
}

fn records(file: &Path, id: &str) -> bool {
    fs::read_to_string(file).is_ok_and(|text| {
        text.lines().any(|line| {
            serde_json::from_str::<Value>(line)
                .is_ok_and(|entry| entry.get("session_id").and_then(Value::as_str) == Some(id))
        })
    })
}

fn history_root(sandbox: &Path) -> io::Result<PathBuf> {
    let home = match std::env::var_os("GROK_HOME").filter(|home| !home.is_empty()) {
        Some(home) => sandbox.join(home),
        None => PathBuf::from(std::env::var_os("USERPROFILE").ok_or(io::ErrorKind::NotFound)?).join(".grok"),
    };
    Ok(home.join("sessions"))
}

fn history_files(sandbox: &Path) -> io::Result<Vec<PathBuf>> {
    history_files_in(&history_root(sandbox)?, sandbox)
}

fn history_files_in(root: &Path, sandbox: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let mut targets = vec![path_key(&sandbox.to_string_lossy())];
    if let Ok(real) = sandbox.canonicalize() {
        targets.push(path_key(&real.to_string_lossy()));
    }
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let bucket = entry.path();
        let cwd = fs::read_to_string(bucket.join(".cwd"))
            .ok()
            .or_else(|| percent_decode(&entry.file_name().to_string_lossy()));
        if cwd.is_some_and(|cwd| targets.contains(&path_key(cwd.trim()))) {
            files.push(bucket.join("prompt_history.jsonl"));
        }
    }
    Ok(files)
}

fn clear(files: Vec<PathBuf>) -> io::Result<()> {
    for file in files {
        match fs::remove_file(file) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
            _ => {}
        }
    }
    Ok(())
}

fn path_key(path: &str) -> String {
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    path.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

fn percent_decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        if byte == b'%' {
            let hex = std::str::from_utf8(tail.get(..2)?).ok()?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
            rest = &tail[2..];
        } else {
            bytes.push(byte);
            rest = tail;
        }
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_only_recorded_session_ids() {
        let dir = std::env::temp_dir().join(format!("buddy-sessions-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let id = Uuid::new_v4().to_string();
        fs::write(dir.join(&id), b"").unwrap();
        fs::write(dir.join("--all"), b"").unwrap();
        assert_eq!(leftovers(&dir), vec![id]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clears_only_the_sandbox_prompt_history() {
        let root = std::env::temp_dir().join(format!("buddy-history-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let sandbox = Path::new(r"C:\Users\me\desktop-llm-buddy\sandbox");
        let encoded = root.join("C%3A%5CUsers%5Cme%5Cdesktop-llm-buddy%5Csandbox");
        let hashed = root.join("sandbox-0123abcd");
        let other = root.join("C%3A%5CUsers%5Cme%5Cwork");
        for bucket in [&encoded, &hashed, &other] {
            fs::create_dir_all(bucket).unwrap();
            fs::write(bucket.join("prompt_history.jsonl"), "{\"session_id\":\"a\"}\n").unwrap();
        }
        fs::write(hashed.join(".cwd"), sandbox.to_string_lossy().as_bytes()).unwrap();

        assert!(release_history_in(&root, sandbox, "a", false).unwrap());
        assert!(encoded.join("prompt_history.jsonl").exists());
        assert!(release_history_in(&root, sandbox, "a", true).unwrap());
        assert!(!release_history_in(&root, sandbox, "a", true).unwrap());

        assert!(!encoded.join("prompt_history.jsonl").exists());
        assert!(!hashed.join("prompt_history.jsonl").exists());
        assert!(other.join("prompt_history.jsonl").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
