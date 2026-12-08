//! Passphrase-sealed blobs. The sync server and a copied bundle see ciphertext only.

use argon2::{Algorithm, Argon2, Params, Version};
use base64::{Engine, engine::general_purpose::STANDARD};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Sealed {
    pub salt: String,
    pub nonce: String,
    pub ciphertext: String,
}

pub fn seal_bytes(passphrase: &str, plain: &[u8]) -> Result<Sealed, String> {
    if passphrase.is_empty() {
        return Err("set a sync passphrase before encrypting".into());
    }
    let salt = random_bytes::<16>();
    let nonce = random_bytes::<24>();
    let key = derive(passphrase, &salt)?;
    let cipher = XChaCha20Poly1305::new((&key).into());
    let ciphertext = cipher
        .encrypt(XNonce::from_slice(&nonce), plain)
        .map_err(|_| "encryption failed".to_string())?;
    Ok(Sealed {
        salt: STANDARD.encode(salt),
        nonce: STANDARD.encode(nonce),
        ciphertext: STANDARD.encode(ciphertext),
    })
}

pub fn open_sealed(passphrase: &str, sealed: &Sealed) -> Result<Vec<u8>, String> {
    if passphrase.is_empty() {
        return Err("set a sync passphrase before decrypting".into());
    }
    let salt = STANDARD
        .decode(sealed.salt.as_bytes())
        .map_err(|_| "bad salt".to_string())?;
    let nonce = STANDARD
        .decode(sealed.nonce.as_bytes())
        .map_err(|_| "bad nonce".to_string())?;
    let ciphertext = STANDARD
        .decode(sealed.ciphertext.as_bytes())
        .map_err(|_| "bad ciphertext".to_string())?;
    if nonce.len() != 24 {
        return Err("bad nonce".into());
    }
    let key = derive(passphrase, &salt)?;
    let cipher = XChaCha20Poly1305::new((&key).into());
    cipher
        .decrypt(XNonce::from_slice(&nonce), ciphertext.as_slice())
        .map_err(|_| "could not decrypt; the passphrase does not match".to_string())
}

fn derive(passphrase: &str, salt: &[u8]) -> Result<[u8; 32], String> {
    let params = Params::new(8 * 1024, 2, 1, Some(32)).map_err(|err| err.to_string())?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = [0u8; 32];
    argon
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|err| err.to_string())?;
    Ok(key)
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    getrandom::getrandom(&mut bytes).expect("os random");
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_wrong_passphrase() {
        let sealed = seal_bytes("correct horse", b"hello").unwrap();
        assert_eq!(open_sealed("correct horse", &sealed).unwrap(), b"hello");
        assert!(open_sealed("nope", &sealed).is_err());
        assert!(seal_bytes("", b"x").is_err());
    }
}
