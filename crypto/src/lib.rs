//! Argon2id + XChaCha20-Poly1305 for the backup container in `taskcore::vault`.

#![forbid(unsafe_code)]

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use taskcore::vault::{Crypto, CryptoError, KdfParams, KEY_LEN, NONCE_LEN, SALT_LEN};
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone, Copy, Debug, Default)]
pub struct RustCrypto;

impl Crypto for RustCrypto {
    type Key = Zeroizing<[u8; KEY_LEN]>;
    type Plain = Zeroizing<Vec<u8>>;

    fn random(&self, buf: &mut [u8]) -> Result<(), CryptoError> {
        getrandom::getrandom(buf).map_err(|_| CryptoError)
    }

    fn derive_key(
        &self,
        passphrase: &[u8],
        salt: &[u8; SALT_LEN],
        params: KdfParams,
    ) -> Result<Self::Key, CryptoError> {
        let params = Params::new(params.memory_kib, params.iterations, params.lanes, Some(KEY_LEN))
            .map_err(|_| CryptoError)?;
        let mut key = Zeroizing::new([0u8; KEY_LEN]);
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(passphrase, salt, &mut key[..])
            .map_err(|_| CryptoError)?;
        Ok(key)
    }

    fn seal(
        &self,
        key: &Self::Key,
        nonce: &[u8; NONCE_LEN],
        aad: &[u8],
        plaintext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        XChaCha20Poly1305::new_from_slice(&key[..])
            .map_err(|_| CryptoError)?
            .encrypt(XNonce::from_slice(nonce), Payload { msg: plaintext, aad })
            .map_err(|_| CryptoError)
    }

    fn open(
        &self,
        key: &Self::Key,
        nonce: &[u8; NONCE_LEN],
        aad: &[u8],
        ciphertext: &[u8],
    ) -> Result<Self::Plain, CryptoError> {
        XChaCha20Poly1305::new_from_slice(&key[..])
            .map_err(|_| CryptoError)?
            .decrypt(XNonce::from_slice(nonce), Payload { msg: ciphertext, aad })
            .map(Zeroizing::new)
            .map_err(|_| CryptoError)
    }

    fn wipe(&self, buf: &mut Vec<u8>) {
        buf.zeroize();
    }
}
