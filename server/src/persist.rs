//! 單局自動存檔：JSON 寫入 `saves/game.save.json`（可用 `SAVE_PATH` 覆寫）。

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::game::GameLoop;
use crate::models::GameState;

const SAVE_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersistedSave {
    pub version: u32,
    pub rng_state: u32,
    pub state: GameState,
    pub last_omens: Vec<String>,
}

pub fn save_path() -> PathBuf {
    std::env::var("SAVE_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("saves/game.save.json"))
}

pub fn load(path: &Path) -> Option<PersistedSave> {
    let raw = fs::read_to_string(path).ok()?;
    let saved: PersistedSave = serde_json::from_str(&raw).ok()?;
    if saved.version != SAVE_VERSION {
        tracing::warn!(
            "存檔版本 {} 與目前 {} 不符，略過載入",
            saved.version,
            SAVE_VERSION
        );
        return None;
    }
    Some(saved)
}

pub fn save(path: &Path, game: &GameLoop, last_omens: &[String]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let payload = PersistedSave {
        version: SAVE_VERSION,
        rng_state: game.rng_state(),
        state: game.state.clone(),
        last_omens: last_omens.to_vec(),
    };
    let json = serde_json::to_string_pretty(&payload).map_err(std::io::Error::other)?;
    let tmp = path.with_extension("save.tmp");
    fs::write(&tmp, json)?;
    fs::rename(tmp, path)?;
    Ok(())
}

pub fn try_load_game() -> Option<(GameLoop, Vec<String>)> {
    let path = save_path();
    let saved = load(&path)?;
    tracing::info!(
        "載入存檔 {}（第 {} 天）",
        path.display(),
        saved.state.current_day
    );
    Some((GameLoop::from_saved(saved.state, saved.rng_state), saved.last_omens))
}

pub fn remove_save() -> std::io::Result<()> {
    let path = save_path();
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::GameConfig;
    use crate::models::Agent;

    #[test]
    fn save_roundtrip() {
        let cfg = GameConfig::default();
        let game = GameLoop::new(vec![Agent::protagonist(&cfg)], cfg, 42);
        let dir = std::env::temp_dir().join(format!("ei-save-test-{}", std::process::id()));
        let path = dir.join("game.save.json");
        let _ = fs::remove_dir_all(&dir);
        save(&path, &game, &["test omen".to_string()]).unwrap();
        let loaded = load(&path).expect("load save");
        assert_eq!(loaded.rng_state, game.rng_state());
        assert_eq!(loaded.state.current_day, game.state.current_day);
        assert_eq!(loaded.last_omens, vec!["test omen".to_string()]);
        let restored = GameLoop::from_saved(loaded.state, loaded.rng_state);
        assert_eq!(restored.state.current_day, game.state.current_day);
        let _ = fs::remove_dir_all(dir);
    }
}
