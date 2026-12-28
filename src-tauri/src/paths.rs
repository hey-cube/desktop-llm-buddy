use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Paths {
    pub sandbox: PathBuf,
    pub settings: PathBuf,
    pub memory: PathBuf,
    pub temp: PathBuf,
    pub models: PathBuf,
    pub tts_script: PathBuf,
    pub cancel_flag: PathBuf,
    pub sessions: PathBuf,
}

impl Paths {
    pub fn new() -> Self {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let root = base.join("desktop-llm-buddy");
        Self {
            sandbox: root.join("sandbox"),
            settings: root.join("settings.json"),
            memory: root.join("memory.json"),
            temp: root.join("tmp"),
            models: root.join("models"),
            tts_script: root.join("tts.ps1"),
            cancel_flag: root.join("tmp").join("tts-cancel"),
            sessions: root.join("sessions"),
        }
    }

    pub fn ensure(&self) -> io::Result<()> {
        fs::create_dir_all(self.sandbox.join(".cursor"))?;
        fs::create_dir_all(&self.temp)?;
        fs::create_dir_all(&self.models)?;
        fs::write(
            self.sandbox.join(".cursor").join("cli.json"),
            include_str!("../sandbox-cli.json"),
        )?;
        fs::write(&self.tts_script, include_str!("../tts.ps1"))?;
        Ok(())
    }
}

pub fn cleanup_temp(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("utt-") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

pub fn quarantine(path: &Path) {
    let _ = fs::rename(path, path.with_extension("json.bad"));
}

pub fn restore_backup(path: &Path) {
    if path.exists() {
        return;
    }
    let backup = path.with_extension("json.bak");
    if backup.is_file() {
        let _ = fs::rename(backup, path);
    }
}

pub fn store_json(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, text).map_err(|err| err.to_string())?;
    replace_file(&temp, path).map_err(|err| err.to_string())
}

fn replace_file(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        if to.exists() {
            let backup = to.with_extension("json.bak");
            let _ = fs::remove_file(&backup);
            fs::rename(to, &backup)?;
            match fs::rename(from, to) {
                Ok(()) => {
                    let _ = fs::remove_file(&backup);
                    Ok(())
                }
                Err(err) => {
                    let _ = fs::rename(&backup, to);
                    Err(err)
                }
            }
        } else {
            fs::rename(from, to)
        }
    }
    #[cfg(not(windows))]
    {
        fs::rename(from, to)
    }
}

pub fn prepare(command: &mut Command) {
    for (name, _) in std::env::vars_os() {
        if is_secret_env(&name.to_string_lossy()) {
            command.env_remove(name);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
}

fn is_secret_env(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    if name.starts_with("CURSOR_") || name.starts_with("GROK_") || name.starts_with("XAI_") {
        return false;
    }
    ["TOKEN", "SECRET", "PASSWORD", "API_KEY", "ACCESS_KEY"]
        .iter()
        .any(|marker| name.contains(marker))
}

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn sidecar_script_in(root: &Path) -> PathBuf {
    root.join("sidecar").join("transcribe.mjs")
}

pub fn runtime_root() -> PathBuf {
    let repo = repo_root();
    if cfg!(debug_assertions) && sidecar_script_in(&repo).is_file() {
        return repo;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if sidecar_script_in(dir).is_file() {
                return dir.to_path_buf();
            }
        }
    }
    repo
}

pub fn sidecar_script() -> PathBuf {
    sidecar_script_in(&runtime_root())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_json_replaces_an_existing_file() {
        let path = std::env::temp_dir().join(format!("buddy-store-{}.json", std::process::id()));
        store_json(&path, "{\"n\":1}").unwrap();
        store_json(&path, "{\"n\":2}").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"n\":2}");
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("json.tmp"));
        let _ = fs::remove_file(path.with_extension("json.bak"));
    }

    #[test]
    fn strips_unrelated_secrets() {
        assert!(is_secret_env("GH_TOKEN"));
        assert!(is_secret_env("OPENAI_API_KEY"));
        assert!(!is_secret_env("XAI_API_KEY"));
        assert!(!is_secret_env("PATH"));
    }

    #[test]
    fn restore_backup_recovers_a_missing_file() {
        let path = std::env::temp_dir().join(format!("buddy-restore-{}.json", std::process::id()));
        let backup = path.with_extension("json.bak");
        let _ = fs::remove_file(&path);
        fs::write(&backup, "{\"n\":3}").unwrap();
        restore_backup(&path);
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"n\":3}");
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&backup);
    }
}
