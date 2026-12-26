//! Copies the skin of a Minecraft account. Clients only show skins that Mojang signed.

use serde::{Deserialize, Serialize};
use wasip3::{
    http::{
        client,
        types::{Fields, Request, RequestOptions, Response, Scheme},
    },
    wit_future,
};

const TIMEOUT_NANOSECONDS: u64 = 5_000_000_000;

#[derive(Clone, Serialize, Deserialize)]
pub struct Skin {
    /// The account it was copied from.
    pub username: String,
    pub value: String,
    pub signature: String,
}

#[derive(Deserialize)]
struct Account {
    id: String,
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
    let account = get(
        "api.mojang.com",
        &format!("/users/profiles/minecraft/{username}"),
    )
    .await?
    .ok_or_else(unknown)?;
    let Account { id } = parse(&account)?;
    if id.len() != 32 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("Mojang sent an unexpected answer".into());
    }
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

fn parse<'a, T: Deserialize<'a>>(json: &'a [u8]) -> Result<T, String> {
    serde_json::from_slice(json).map_err(|error| {
        tracing::warn!("Unexpected answer from Mojang: {error}");
        "Mojang sent an unexpected answer".into()
    })
}

/// The body, or `None` when Mojang does not know the account.
async fn get(host: &str, path: &str) -> Result<Option<Vec<u8>>, String> {
    let failed = |error: String| {
        tracing::warn!("Could not get https://{host}{path}: {error}");
        "Mojang could not be reached. Try again later".to_string()
    };
    let options = RequestOptions::new();
    let _ = options.set_connect_timeout(Some(TIMEOUT_NANOSECONDS));
    let _ = options.set_first_byte_timeout(Some(TIMEOUT_NANOSECONDS));
    let _ = options.set_between_bytes_timeout(Some(TIMEOUT_NANOSECONDS));

    let (trailers, no_trailers) = wit_future::new(|| Ok(None));
    drop(trailers);
    let (request, _sent) = Request::new(Fields::new(), None, no_trailers, Some(options));
    request
        .set_scheme(Some(&Scheme::Https))
        .and_then(|()| request.set_authority(Some(host)))
        .and_then(|()| request.set_path_with_query(Some(path)))
        .map_err(|()| failed("invalid address".into()))?;
    let response = client::send(request)
        .await
        .map_err(|error| failed(format!("{error:?}")))?;
    match response.get_status_code() {
        200 => {}
        204 | 404 => return Ok(None),
        status => return Err(failed(format!("status {status}"))),
    }
    let (done, received) = wit_future::new(|| Ok(()));
    let (body, end) = Response::consume_body(response, received);
    let body = body.collect().await;
    drop(done);
    end.await.map_err(|error| failed(format!("{error:?}")))?;
    Ok(Some(body))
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
