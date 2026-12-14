use base64::Engine;
use serde::Serialize;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const MAX_PNG_BYTES: u64 = 8_000_000;

#[derive(Serialize)]
pub struct CharacterImages {
    pub idle: String,
    pub talk: String,
}

pub fn images(character_dir: Option<&str>) -> CharacterImages {
    if let Some(dir) = character_dir {
        if let Some(images) = load_dir(Path::new(dir)) {
            return images;
        }
    }
    CharacterImages {
        idle: data_url(include_bytes!("../../assets/default/idle.png")),
        talk: data_url(include_bytes!("../../assets/default/talk.png")),
    }
}

pub fn validate_character_dir(dir: &Path) -> Result<(), String> {
    let dir = dir
        .canonicalize()
        .map_err(|_| "フォルダを読めません".to_string())?;
    if !dir.is_dir() {
        return Err("フォルダを選んでください".into());
    }
    for name in ["idle.png", "talk.png"] {
        let file = contained_file(&dir, name)?;
        let metadata = fs::metadata(&file).map_err(|_| format!("{name} がありません"))?;
        if metadata.len() > MAX_PNG_BYTES {
            return Err(format!("{name} が大きすぎます"));
        }
        let mut header = [0_u8; 8];
        let mut handle = File::open(&file).map_err(|_| format!("{name} を読めません"))?;
        handle
            .read_exact(&mut header)
            .map_err(|_| format!("{name} が PNG ではありません"))?;
        if &header != PNG_MAGIC {
            return Err(format!("{name} が PNG ではありません"));
        }
    }
    Ok(())
}

fn load_dir(dir: &Path) -> Option<CharacterImages> {
    let dir = dir.canonicalize().ok()?;
    let idle = fs::read(contained_file(&dir, "idle.png").ok()?).ok()?;
    let talk = fs::read(contained_file(&dir, "talk.png").ok()?).ok()?;
    if idle.len() as u64 > MAX_PNG_BYTES || talk.len() as u64 > MAX_PNG_BYTES {
        return None;
    }
    if !idle.starts_with(PNG_MAGIC) || !talk.starts_with(PNG_MAGIC) {
        return None;
    }
    Some(CharacterImages {
        idle: data_url(&idle),
        talk: data_url(&talk),
    })
}

fn contained_file(dir: &Path, name: &str) -> Result<PathBuf, String> {
    if name != "idle.png" && name != "talk.png" {
        return Err("読み取れるファイルは idle.png と talk.png だけです".into());
    }
    let file = dir
        .join(name)
        .canonicalize()
        .map_err(|_| format!("{name} がありません"))?;
    if !file.starts_with(dir) {
        return Err("フォルダの外は読めません".into());
    }
    Ok(file)
}

fn data_url(bytes: &[u8]) -> String {
    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_folder_with_both_pngs() {
        let dir = std::env::temp_dir().join(format!("buddy-character-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("idle.png"), PNG_MAGIC).unwrap();
        fs::write(dir.join("talk.png"), PNG_MAGIC).unwrap();
        assert!(validate_character_dir(&dir).is_ok());
        let _ = fs::remove_file(dir.join("idle.png"));
        assert!(validate_character_dir(&dir).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
