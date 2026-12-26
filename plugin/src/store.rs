//! Which keys may join, and under which name.

use std::{collections::BTreeMap, fs, path::PathBuf};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::auth::{PublicKey, parse_key};

const MAX_NAME_LENGTH: usize = 16;

#[derive(Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Let unknown keys in and remember them. Anyone with the mod can then join.
    pub trust_first_use: bool,
    /// Put before every name, so key players never take the name of a Mojang account.
    pub name_prefix: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            trust_first_use: false,
            name_prefix: "+".to_string(),
        }
    }
}

pub struct Store {
    folder: PathBuf,
    pub config: Config,
    /// Name without prefix by lowercase hex key.
    players: BTreeMap<String, String>,
}

impl Store {
    pub fn load(folder: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        let config_path = folder.join("config.json");
        let config: Config = read_json(&config_path)?;
        // A character Mojang names cannot have is what keeps the names apart.
        if !config.name_prefix.chars().any(|c| !is_name_char(c))
            || !config.name_prefix.chars().all(|c| c.is_ascii_graphic())
        {
            return Err("name_prefix needs a symbol that Minecraft names cannot contain".into());
        }
        if !config_path.exists() {
            write_json(&config_path, &config)?;
        }
        let players = read_json(&folder.join("players.json"))?;
        Ok(Self {
            folder,
            config,
            players,
        })
    }

    pub fn players(&self) -> impl Iterator<Item = (&String, &String)> {
        self.players.iter()
    }

    /// The in-game name of an approved key.
    pub fn player_name(&self, key: &PublicKey) -> Option<String> {
        let name = self.players.get(&hex::encode(key))?;
        Some(format!("{}{name}", self.config.name_prefix))
    }

    pub fn add(&mut self, name: &str, key: &str) -> Result<(), String> {
        let key = hex::encode(parse_key(key).ok_or("That is not a valid public key")?);
        let max = MAX_NAME_LENGTH.saturating_sub(self.config.name_prefix.len());
        if name.is_empty() || name.len() > max || !name.chars().all(is_name_char) {
            return Err(format!(
                "Names need 1 to {max} letters, digits or underscores"
            ));
        }
        if self
            .players
            .iter()
            .any(|(other, taken)| *other != key && taken.eq_ignore_ascii_case(name))
        {
            return Err(format!("The name {name} belongs to another key"));
        }
        let mut players = self.players.clone();
        players.insert(key, name.to_string());
        self.replace(players)
    }

    pub fn remove(&mut self, name: &str) -> Result<(), String> {
        let mut players = self.players.clone();
        players.retain(|_, other| !other.eq_ignore_ascii_case(name));
        if players.len() == self.players.len() {
            return Err(format!("No key is approved for {name}"));
        }
        self.replace(players)
    }

    /// Only changes memory once the file is written.
    fn replace(&mut self, players: BTreeMap<String, String>) -> Result<(), String> {
        write_json(&self.folder.join("players.json"), &players)?;
        self.players = players;
        Ok(())
    }
}

const fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The default when the file does not exist. A broken file is an error, not an empty list.
fn read_json<T: DeserializeOwned + Default>(path: &PathBuf) -> Result<T, String> {
    match fs::read_to_string(path) {
        Ok(text) => {
            serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

fn write_json<T: Serialize>(path: &PathBuf, value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, text)
        .and_then(|()| fs::rename(&temporary, path))
        .map_err(|error| format!("{}: {error}", path.display()))
}
