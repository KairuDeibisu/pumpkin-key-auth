//! Copies the skin of a Minecraft account. Clients only show skins that Mojang signed.

use serde::{Deserialize, Serialize};

use crate::mojang::{account_id, get, parse};

#[derive(Clone, Serialize, Deserialize)]
pub struct Skin {
    /// The account it was copied from.
    pub username: String,
    pub value: String,
    pub signature: String,
}

#[derive(Deserialize)]
struct Profile {
    name: String,
    properties: Vec<Property>,
}

#[derive(Deserialize)]
struct Property {
    name: String,
    value: String,
    signature: Option<String>,
}

/// `username` must be a valid Minecraft name, as it becomes part of the address.
pub async fn fetch(username: &str) -> Result<Skin, String> {
    let unknown = || format!("There is no Minecraft account named {username}");
    let id = account_id(username).await?.ok_or_else(unknown)?;
    let profile = get(
        "sessionserver.mojang.com",
        &format!("/session/minecraft/profile/{id}?unsigned=false"),
    )
    .await?
    .ok_or_else(unknown)?;
    read_profile(&profile)
}

fn read_profile(json: &[u8]) -> Result<Skin, String> {
    let Profile { name, properties } = parse(json)?;
    properties
        .into_iter()
        .find(|property| property.name == "textures")
        .and_then(|property| {
            Some(Skin {
                username: name,
                value: property.value,
                signature: property.signature?,
            })
        })
        .ok_or_else(|| "That account has no skin".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_takes_signed_skins() {
        let signed = br#"{"id":"00","name":"Notch","properties":[{"name":"textures","value":"dg==","signature":"cw=="}]}"#;
        let skin = read_profile(signed).unwrap();
        assert_eq!(
            (&*skin.username, &*skin.value, &*skin.signature),
            ("Notch", "dg==", "cw==")
        );
        assert!(
            read_profile(br#"{"name":"A","properties":[{"name":"textures","value":"dg=="}]}"#)
                .is_err()
        );
        assert!(read_profile(br#"{"name":"A","properties":[]}"#).is_err());
    }
}
