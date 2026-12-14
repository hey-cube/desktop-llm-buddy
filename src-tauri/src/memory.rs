use crate::speech;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

const MAX_FACTS: usize = 30;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Memory {
    pub facts: Vec<String>,
}

impl Memory {
    pub fn add(&mut self, fact: String, path: &Path) -> Result<(), String> {
        if self.facts.len() >= MAX_FACTS {
            return Err("記憶は30件までです".into());
        }
        let fact = speech::validate_fact(&fact)?;
        self.facts.push(fact);
        save(path, self)
    }

    pub fn delete(&mut self, index: usize, path: &Path) -> Result<(), String> {
        if index >= self.facts.len() {
            return Err("その記憶はありません".into());
        }
        self.facts.remove(index);
        save(path, self)
    }
}

pub fn load(path: &Path) -> Memory {
    let Ok(text) = fs::read_to_string(path) else {
        return Memory::default();
    };
    match serde_json::from_str::<Memory>(&text) {
        Ok(mut memory) => {
            memory.facts.truncate(MAX_FACTS);
            memory.facts.retain(|fact| speech::validate_fact(fact).is_ok());
            memory
        }
        Err(_) => {
            let _ = fs::rename(path, path.with_extension("json.bad"));
            Memory::default()
        }
    }
}

fn save(path: &Path, memory: &Memory) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let text = serde_json::to_string_pretty(memory).map_err(|err| err.to_string())?;
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, text).map_err(|err| err.to_string())?;
    fs::rename(&temp, path).map_err(|err| err.to_string())
}
