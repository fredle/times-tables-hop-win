//! Small persisted preferences in %LOCALAPPDATA%\TimesTablesHop\settings.json.
//! Add app-specific fields here, always with `#[serde(default)]` so older
//! settings files keep loading.

use serde::{Deserialize, Serialize};

use crate::game::{Game, Speed, Way};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    /// Check for updates in the background and install them silently.
    #[serde(default = "default_true")]
    pub auto_update: bool,
    /// Unix seconds of the last background update check, to throttle to once
    /// a day.
    #[serde(default)]
    pub last_update_check: u64,
    /// The game picked on the start screen.
    #[serde(default)]
    pub game: Game,
    /// How it is played: cross the road, mend the bridge, block puzzle.
    #[serde(default)]
    pub way: Way,
    #[serde(default)]
    pub speed: Speed,
    /// The times tables chosen, 1 to 12.
    #[serde(default = "default_tables")]
    pub tables: Vec<u32>,
    /// Best score for each game and way of playing, keyed "tables-road".
    #[serde(default)]
    pub best: std::collections::BTreeMap<String, u32>,
    /// Display language; `None` follows Windows.
    #[serde(default)]
    pub language: Option<crate::i18n::Lang>,
}

fn default_true() -> bool {
    true
}

fn default_tables() -> Vec<u32> {
    vec![2, 5, 10]
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_update: true,
            last_update_check: 0,
            game: Game::default(),
            way: Way::default(),
            speed: Speed::default(),
            tables: default_tables(),
            best: Default::default(),
            language: None,
        }
    }
}

/// The key a best score is kept under.
pub fn best_key(game: Game, way: Way) -> String {
    format!("{}-{}", game.key(), way.key())
}

pub fn data_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into()))
        .join("TimesTablesHop")
}

fn settings_path() -> std::path::PathBuf {
    data_dir().join("settings.json")
}

pub fn load() -> Settings {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(settings: &Settings) {
    let _ = std::fs::create_dir_all(data_dir());
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(settings_path(), json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_settings_file_still_loads() {
        let s: Settings = serde_json::from_str(r#"{"auto_update":false,"last_update_check":5}"#).unwrap();
        assert!(!s.auto_update);
        assert_eq!(s.game, Game::Tables);
        assert_eq!(s.tables, [2, 5, 10]);
    }

    #[test]
    fn choices_and_best_scores_round_trip() {
        let mut s = Settings { game: Game::Spelling, way: Way::Bridge, speed: Speed::Speedy, ..Settings::default() };
        s.best.insert(best_key(Game::Spelling, Way::Bridge), 120);
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.game, Game::Spelling);
        assert_eq!(back.way, Way::Bridge);
        assert_eq!(back.speed, Speed::Speedy);
        assert_eq!(back.best.get("spelling-bridge"), Some(&120));
    }
}
