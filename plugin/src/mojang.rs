//! Asks Mojang about Minecraft accounts.

use serde::Deserialize;
use wasip3::{
    http::{
        client,
        types::{Fields, Request, RequestOptions, Response, Scheme},
    },
    wit_future,
};

const TIMEOUT_NANOSECONDS: u64 = 5_000_000_000;

#[derive(Deserialize)]
struct Account {
    id: String,
}

/// The ID of the account that has this name, or `None` when the name is free.
/// `username` must be a valid Minecraft name, as it becomes part of the address.
pub async fn account_id(username: &str) -> Result<Option<String>, String> {
    let path = format!("/users/profiles/minecraft/{username}");
    let Some(account) = get("api.mojang.com", &path).await? else {
        return Ok(None);
    };
    let Account { id } = parse(&account)?;
    if id.len() != 32 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("Mojang sent an unexpected answer".into());
    }
    Ok(Some(id))
}

/// Fails when a Minecraft account has this name, or when Mojang cannot say.
pub async fn check_name_is_free(username: &str) -> Result<(), String> {
    match account_id(username).await? {
        Some(_) => Err(format!(
            "The username {username} belongs to a Minecraft account. Choose another one"
        )),
        None => Ok(()),
    }
}

pub fn parse<'a, T: Deserialize<'a>>(json: &'a [u8]) -> Result<T, String> {
    serde_json::from_slice(json).map_err(|error| {
        tracing::warn!("Unexpected answer from Mojang: {error}");
        "Mojang sent an unexpected answer".into()
    })
}

/// The body, or `None` when Mojang does not know the account.
pub async fn get(host: &str, path: &str) -> Result<Option<Vec<u8>>, String> {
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
