use crate::paths;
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
        let mut next = self.clone();
        next.facts.push(fact);
        save(path, &next)?;
        *self = next;
        Ok(())
    }

    pub fn delete(&mut self, index: usize, fact: &str, path: &Path) -> Result<(), String> {
        let index = if self.facts.get(index).map(String::as_str) == Some(fact) {
            index
        } else if let Some(found) = self.facts.iter().position(|item| item == fact) {
            found
        } else {
            return Err("その記憶はありません".into());
        };
        let mut next = self.clone();
        next.facts.remove(index);
        save(path, &next)?;
        *self = next;
        Ok(())
    }
}

pub fn load(path: &Path) -> Memory {
    paths::restore_backup(path);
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
            paths::quarantine(path);
            Memory::default()
        }
    }
}

fn save(path: &Path, memory: &Memory) -> Result<(), String> {
    let text = serde_json::to_string_pretty(memory).map_err(|err| err.to_string())?;
    paths::store_json(path, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deletes_the_named_fact_after_the_list_shifts() {
        let path = std::env::temp_dir().join(format!("buddy-memory-{}.json", std::process::id()));
        let mut memory = Memory::default();
        for fact in ["a", "b", "c"] {
            memory.add(fact.into(), &path).unwrap();
        }
        memory.delete(0, "a", &path).unwrap();
        memory.delete(1, "b", &path).unwrap();
        assert_eq!(load(&path).facts, vec!["c".to_string()]);
        assert!(memory.delete(0, "a", &path).is_err());
        let _ = fs::remove_file(path);
    }
}
