use crate::character;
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
    let Ok(text) = fs::read_to_string(path) else {
        return Settings::default();
    };
    let Ok(settings) = serde_json::from_str::<Settings>(&text) else {
        let _ = fs::rename(path, path.with_extension("json.bad"));
        return Settings::default();
    };
    if let Ok(settings) = settings.clone().sanitized() {
        return settings;
    }
    let mut without_character = settings;
    without_character.character_dir = None;
    without_character.sanitized().unwrap_or_default()
}

pub fn save(path: &Path, settings: &Settings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let text = serde_json::to_string_pretty(settings).map_err(|err| err.to_string())?;
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, text).map_err(|err| err.to_string())?;
    fs::rename(&temp, path).map_err(|err| err.to_string())
}
