//! The only file that touches the cipher crates.
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

pub type SecretKey = Zeroizing<[u8; 32]>;

pub fn derive(
    pass: &[u8],
    salt: &[u8],
    memory_kib: u32,
    iterations: u32,
    lanes: u32,
) -> Option<SecretKey> {
    let params = Params::new(memory_kib, iterations, lanes, Some(32)).ok()?;
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(pass, salt, &mut key[..])
        .ok()?;
    Some(key)
}

pub fn seal(key: &SecretKey, nonce: &[u8; 24], aad: &[u8], plain: &[u8]) -> Option<Vec<u8>> {
    XChaCha20Poly1305::new(Key::from_slice(&key[..]))
        .encrypt(XNonce::from_slice(nonce), Payload { msg: plain, aad })
        .ok()
}

pub fn open(key: &SecretKey, nonce: &[u8; 24], aad: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    XChaCha20Poly1305::new(Key::from_slice(&key[..]))
        .decrypt(XNonce::from_slice(nonce), Payload { msg: sealed, aad })
        .ok()
}

pub fn random(buf: &mut [u8]) -> bool {
    getrandom::getrandom(buf).is_ok()
}
