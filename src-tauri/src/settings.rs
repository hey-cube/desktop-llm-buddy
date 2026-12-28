use crate::character;
use crate::paths;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub volume: f32,
    pub scale: f32,
    pub always_on_top: bool,
    pub character_dir: Option<String>,
    pub first_person: String,
    pub address: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            volume: 0.85,
            scale: 1.0,
            always_on_top: true,
            character_dir: None,
            first_person: "わたし".into(),
            address: "あなた".into(),
        }
    }
}

impl Settings {
    pub fn sanitized_keeping(mut self, kept: Option<&str>) -> Result<Self, String> {
        if self.character_dir.as_deref() == kept {
            let dir = self.character_dir.take();
            let mut settings = self.sanitized()?;
            settings.character_dir = dir;
            return Ok(settings);
        }
        self.sanitized()
    }

    pub fn sanitized(mut self) -> Result<Self, String> {
        self.volume = self.volume.clamp(0.0, 1.0);
        self.scale = self.scale.clamp(0.6, 1.8);
        self.first_person = self.first_person.trim().to_string();
        self.address = self.address.trim().to_string();
        if self.first_person.is_empty() || self.first_person.chars().count() > 24 {
            return Err("一人称は1文字から24文字にしてください".into());
        }
        if self.address.is_empty() || self.address.chars().count() > 40 {
            return Err("呼び方は1文字から40文字にしてください".into());
        }
        if let Some(dir) = self.character_dir.clone() {
            if dir.trim().is_empty() {
                self.character_dir = None;
            } else {
                let path = Path::new(dir.trim());
                character::validate_character_dir(path)?;
                self.character_dir = Some(
                    path.canonicalize()
                        .map_err(|_| "フォルダを読めません".to_string())?
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
        Ok(self)
    }
}

pub fn load(path: &Path) -> Settings {
    paths::restore_backup(path);
    let Ok(text) = fs::read_to_string(path) else {
        return Settings::default();
    };
    let Ok(mut settings) = serde_json::from_str::<Settings>(&text) else {
        paths::quarantine(path);
        return Settings::default();
    };
    let dir = settings
        .character_dir
        .take()
        .map(|dir| dir.trim().to_string())
        .filter(|dir| !dir.is_empty());
    match settings.sanitized() {
        Ok(settings) => Settings { character_dir: dir, ..settings },
        Err(_) => Settings::default(),
    }
}

pub fn save(path: &Path, settings: &Settings) -> Result<(), String> {
    let text = serde_json::to_string_pretty(settings).map_err(|err| err.to_string())?;
    paths::store_json(path, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_ranges_and_rejects_blank_names() {
        let settings = Settings { volume: 2.0, scale: 0.1, ..Settings::default() }.sanitized().unwrap();
        assert_eq!(settings.volume, 1.0);
        assert_eq!(settings.scale, 0.6);
        assert!(Settings { address: " ".into(), ..Settings::default() }.sanitized().is_err());
    }

    #[test]
    fn keeps_an_unavailable_folder_only_when_unchanged() {
        let missing = std::env::temp_dir().join("buddy-missing-folder").to_string_lossy().into_owned();
        let settings = Settings { character_dir: Some(missing.clone()), ..Settings::default() };
        let kept = settings.clone().sanitized_keeping(Some(&missing)).unwrap();
        assert_eq!(kept.character_dir.as_deref(), Some(missing.as_str()));
        assert!(settings.sanitized_keeping(None).is_err());
    }

    #[test]
    fn load_keeps_an_unavailable_folder() {
        let path = std::env::temp_dir().join(format!("buddy-settings-{}.json", std::process::id()));
        let missing = std::env::temp_dir().join("buddy-missing-folder").to_string_lossy().into_owned();
        let settings = Settings { character_dir: Some(missing.clone()), volume: 3.0, ..Settings::default() };
        save(&path, &settings).unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.character_dir.as_deref(), Some(missing.as_str()));
        assert_eq!(loaded.volume, 1.0);
        let _ = fs::remove_file(path);
    }
}
