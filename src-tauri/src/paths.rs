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

pub fn store_json(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, text).map_err(|err| err.to_string())?;
    fs::rename(&temp, path).map_err(|err| err.to_string())
}

pub fn hide(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
}

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

pub fn sidecar_script() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../sidecar/transcribe.mjs")
}
