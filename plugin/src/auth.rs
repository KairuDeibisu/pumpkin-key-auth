//! The login proof: the client signs its connection's server hash with its Ed25519 key.

use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};

pub const CHANNEL: &str = "pumpkin_key_auth:login";

/// Must match `KeyAuth.SIGNATURE_CONTEXT` in the mod.
const SIGNATURE_CONTEXT: &[u8] = b"pumpkin-key-auth:v1\0";
const KEY_LENGTH: usize = 32;
const ANSWER_LENGTH: usize = KEY_LENGTH + 64;

pub type PublicKey = [u8; KEY_LENGTH];

fn signed_message(server_hash: &str) -> Vec<u8> {
    [SIGNATURE_CONTEXT, server_hash.as_bytes()].concat()
}

/// The key the client proved it holds. `answer` is the public key followed by the signature.
pub fn verify(answer: &[u8], server_hash: &str) -> Option<PublicKey> {
    if answer.len() != ANSWER_LENGTH {
        return None;
    }
    let (key, signature) = answer.split_at(KEY_LENGTH);
    let key: PublicKey = key.try_into().ok()?;
    let signature = Signature::from_slice(signature).ok()?;
    VerifyingKey::from_bytes(&key)
        .ok()?
        .verify_strict(&signed_message(server_hash), &signature)
        .ok()?;
    Some(key)
}

/// A stable UUID for the key. Version 8, so it never equals a Mojang (4) or offline (3) UUID.
pub fn player_uuid(key: &PublicKey) -> (u64, u64) {
    let hash = Sha256::new()
        .chain_update(b"pumpkin-key-auth:uuid\0")
        .chain_update(key)
        .finalize();
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&hash[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x80;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let id = u128::from_be_bytes(bytes);
    ((id >> 64) as u64, id as u64)
}

pub fn parse_key(text: &str) -> Option<PublicKey> {
    let key: PublicKey = hex::decode(text).ok()?.try_into().ok()?;
    VerifyingKey::from_bytes(&key).ok()?;
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn only_accepts_a_signature_over_this_connection() {
        let signer = SigningKey::from_bytes(&[7; 32]);
        let key = signer.verifying_key().to_bytes();
        let signature = signer.sign(b"pumpkin-key-auth:v1\0HASH").to_bytes();
        let answer = [&key[..], &signature[..]].concat();

        assert_eq!(verify(&answer, "HASH"), Some(key));
        assert_eq!(verify(&answer, "OTHER"), None);
        assert_eq!(verify(&answer[..95], "HASH"), None);
        let mut other_key = answer;
        other_key[..32]
            .copy_from_slice(&SigningKey::from_bytes(&[8; 32]).verifying_key().to_bytes());
        assert_eq!(verify(&other_key, "HASH"), None);
    }

    /// Made by the mod's `Identity.prove`.
    #[test]
    fn accepts_an_answer_from_the_mod() {
        let answer = hex::decode(concat!(
            "378d551d5d056d441d853fcdf5d759d82ba3e8c43aeb3e684e7ce3d275daf379",
            "92fad7704b3a9fe5e4a3f5303771094658def668d011cb4bd9b832717d17dc45",
            "a23c52b5580a0d4ff595244d0ce8965251e7a2a2494b58cd20db0f814fd2400a",
        ))
        .unwrap();
        assert!(verify(&answer, "TF46N7AVRJ5PNOUJONAKO5PN3BP7JGB3UTQMBK7S").is_some());
    }
}
