//! Which keys may join, and the username each one is bound to.

use std::{collections::BTreeMap, fs, path::PathBuf};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{
    auth::{PublicKey, parse_key, player_uuid},
    skin::Skin,
};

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
    /// Username by lowercase hex key.
    players: BTreeMap<String, String>,
    /// Chosen skin by lowercase hex key.
    skins: BTreeMap<String, Skin>,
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
        if config.name_prefix.len() >= MAX_NAME_LENGTH {
            return Err("name_prefix leaves no room for a name".into());
        }
        if !config_path.exists() {
            write_json(&config_path, &config)?;
        }
        let players = read_json(&folder.join("players.json"))?;
        let skins = read_json(&folder.join("skins.json"))?;
        Ok(Self {
            folder,
            config,
            players,
            skins,
        })
    }

    pub fn players(&self) -> impl Iterator<Item = (&String, &String)> {
        self.players.iter()
    }

    /// The username an approved key is bound to.
    pub fn username(&self, key: &PublicKey) -> Option<&str> {
        self.players.get(&hex::encode(key)).map(String::as_str)
    }

    /// The approved key of a player in the game. Players with a Minecraft account have none.
    pub fn key_of(&self, player: (u64, u64)) -> Option<PublicKey> {
        self.players
            .keys()
            .filter_map(|key| parse_key(key))
            .find(|key| player_uuid(key) == player)
    }

    pub fn skin(&self, key: &PublicKey) -> Option<&Skin> {
        self.skins.get(&hex::encode(key))
    }

    /// `None` goes back to the default skin.
    pub fn set_skin(&mut self, key: &PublicKey, skin: Option<Skin>) -> Result<(), String> {
        let key = hex::encode(key);
        if !self.players.contains_key(&key) {
            return Err("Your key is not approved".into());
        }
        let mut skins = self.skins.clone();
        match skin {
            Some(skin) => skins.insert(key, skin),
            None => skins.remove(&key),
        };
        write_json(&self.folder.join("skins.json"), &skins)?;
        self.skins = skins;
        Ok(())
    }

    /// The name in the game: the prefix and the username, cut to the length Minecraft allows.
    pub fn game_name(&self, username: &str) -> String {
        let prefix = &self.config.name_prefix;
        let room = MAX_NAME_LENGTH.saturating_sub(prefix.len());
        prefix.chars().chain(username.chars().take(room)).collect()
    }

    /// Whether the key is already bound to this username. Fails when it cannot be.
    pub fn check(&self, name: &str, key: &PublicKey) -> Result<bool, String> {
        if !is_username(name) {
            return Err(format!(
                "Names need 1 to {MAX_NAME_LENGTH} letters, digits or underscores"
            ));
        }
        // Long usernames can differ only in the part that is cut off.
        let game_name = self.game_name(name);
        let bound = self.username(key);
        let key = hex::encode(key);
        if self.players.iter().any(|(other, taken)| {
            *other != key && self.game_name(taken).eq_ignore_ascii_case(&game_name)
        }) {
            return Err(format!("The name {name} belongs to another key"));
        }
        Ok(bound.is_some_and(|bound| bound.eq_ignore_ascii_case(name)))
    }

    pub fn add(&mut self, name: &str, key: &PublicKey) -> Result<(), String> {
        self.check(name, key)?;
        let mut players = self.players.clone();
        players.insert(hex::encode(key), name.to_string());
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

pub fn is_username(name: &str) -> bool {
    (1..=MAX_NAME_LENGTH).contains(&name.len()) && name.chars().all(is_name_char)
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

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;

    #[test]
    fn long_usernames_keep_their_binding_and_never_share_a_game_name() {
        let folder = std::env::temp_dir().join(format!("key-auth-test-{}", std::process::id()));
        let mut store = Store::load(folder.clone()).unwrap();
        let keys = [1, 2].map(|seed| {
            SigningKey::from_bytes(&[seed; 32])
                .verifying_key()
                .to_bytes()
        });
        let [first, second] = &keys;

        assert_eq!(store.check("Sixteen_Letters1", first), Ok(false));
        store.add("Sixteen_Letters1", first).unwrap();
        assert_eq!(store.username(&keys[0]), Some("Sixteen_Letters1"));
        assert_eq!(store.game_name("Sixteen_Letters1"), "+Sixteen_Letters");
        assert_eq!(store.check("SIXTEEN_letters1", first), Ok(true));
        assert_eq!(store.check("Renamed", first), Ok(false));
        assert!(store.add("sixteen_letters2", second).is_err());
        assert!(store.add("Seventeen_Letters", second).is_err());
        assert_eq!(store.username(&keys[1]), None);
        fs::remove_dir_all(folder).unwrap();
    }
}
