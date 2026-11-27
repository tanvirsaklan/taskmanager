//! The encrypted backup: a ZIP archive holding one sealed container.
//!
//! ```text
//! offset  size  field
//!      0     8  magic "TMVAULT\0"
//!      8     2  format version (1)
//!     10     1  key derivation: 1 = Argon2id v1.3
//!     11     1  cipher: 1 = XChaCha20-Poly1305
//!     12     4  Argon2 memory (KiB)
//!     16     4  Argon2 iterations
//!     20     4  Argon2 lanes
//!     24    16  salt
//!     40    24  nonce
//!     64     8  plaintext length
//!     72     n  ciphertext, followed by the 16-byte tag
//! ```
//! All integers are little-endian. The whole header is authenticated as
//! associated data, so changing any bit of the file makes opening fail.
//!
//! The cryptography itself is injected through [`Crypto`]; the app supplies
//! audited RustCrypto implementations (see the `taskcrypto` crate).

use std::fmt;

use crate::codec::{self, CodecError};
use crate::date::DateTime;
use crate::model::AppData;
use crate::zip::{self, ZipError};

pub const ENTRY_NAME: &str = "tasks.vault";
pub const MAGIC: &[u8; 8] = b"TMVAULT\0";
pub const VERSION: u16 = 1;
pub const HEADER_LEN: usize = 72;
pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 24;
pub const KEY_LEN: usize = 32;
pub const TAG_LEN: usize = 16;
pub const MAX_PLAINTEXT: usize = 16 * 1024 * 1024;
/// Largest file the app will even read.
pub const MAX_FILE: usize = MAX_PLAINTEXT + HEADER_LEN + TAG_LEN + zip::overhead(ENTRY_NAME.len());

pub const MIN_PASSPHRASE: usize = 10;
pub const MAX_PASSPHRASE_BYTES: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KdfParams {
    pub memory_kib: u32,
    pub iterations: u32,
    pub lanes: u32,
}

impl KdfParams {
    /// Used for new backups: 64 MiB, 3 passes.
    pub const STANDARD: KdfParams = KdfParams { memory_kib: 64 * 1024, iterations: 3, lanes: 1 };

    /// Bounds applied to untrusted files: the floor blocks downgraded settings,
    /// the ceiling blocks files crafted to exhaust memory or time.
    pub fn acceptable(self) -> bool {
        (19 * 1024..=256 * 1024).contains(&self.memory_kib)
            && (2..=10).contains(&self.iterations)
            && (1..=4).contains(&self.lanes)
    }
}

/// Any failure inside the cryptographic library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CryptoError;

pub trait Crypto {
    /// Should erase itself when dropped.
    type Key;
    /// Decrypted bytes; should erase itself when dropped.
    type Plain: AsRef<[u8]>;

    /// Fills `buf` from the operating system's secure random source.
    fn random(&self, buf: &mut [u8]) -> Result<(), CryptoError>;
    fn derive_key(
        &self,
        passphrase: &[u8],
        salt: &[u8; SALT_LEN],
        params: KdfParams,
    ) -> Result<Self::Key, CryptoError>;
    /// Authenticated encryption; returns ciphertext followed by the tag.
    fn seal(
        &self,
        key: &Self::Key,
        nonce: &[u8; NONCE_LEN],
        aad: &[u8],
        plaintext: &[u8],
    ) -> Result<Vec<u8>, CryptoError>;
    /// Must fail unless key, nonce, `aad` and ciphertext are all authentic.
    fn open(
        &self,
        key: &Self::Key,
        nonce: &[u8; NONCE_LEN],
        aad: &[u8],
        ciphertext: &[u8],
    ) -> Result<Self::Plain, CryptoError>;
    /// Overwrites sensitive bytes.
    fn wipe(&self, buf: &mut Vec<u8>);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultError {
    WeakPassphrase,
    NotABackup,
    Damaged,
    TooLarge,
    UnsupportedVersion,
    /// Deliberately indistinguishable.
    WrongPassphraseOrTampered,
    Crypto,
    BadContents(CodecError),
    VerificationFailed,
}

impl fmt::Display for VaultError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VaultError::WeakPassphrase => write!(
                f,
                "Use a passphrase of at least {MIN_PASSPHRASE} characters, not all the same."
            ),
            VaultError::NotABackup => f.write_str("This file is not a Task Manager backup."),
            VaultError::Damaged => f.write_str("The backup file is damaged or incomplete."),
            VaultError::TooLarge => f.write_str("The file is too large to be a backup."),
            VaultError::UnsupportedVersion => {
                f.write_str("This backup was made by a newer app version.")
            }
            VaultError::WrongPassphraseOrTampered => {
                f.write_str("Wrong passphrase, or the file has been altered.")
            }
            VaultError::Crypto => f.write_str("Encryption failed on this device."),
            VaultError::BadContents(e) => write!(f, "The backup contents are invalid: {e}."),
            VaultError::VerificationFailed => {
                f.write_str("The new backup failed its self-check and was discarded.")
            }
        }
    }
}

impl std::error::Error for VaultError {}

impl From<ZipError> for VaultError {
    fn from(e: ZipError) -> Self {
        match e {
            ZipError::Unsupported => VaultError::NotABackup,
            ZipError::Damaged => VaultError::Damaged,
            ZipError::TooLarge => VaultError::TooLarge,
        }
    }
}

pub fn check_passphrase(passphrase: &str) -> Result<(), VaultError> {
    let mut chars = passphrase.chars();
    let first = chars.next();
    let varied = chars.any(|c| Some(c) != first);
    if passphrase.chars().count() < MIN_PASSPHRASE
        || passphrase.len() > MAX_PASSPHRASE_BYTES
        || !varied
    {
        return Err(VaultError::WeakPassphrase);
    }
    Ok(())
}

struct Header {
    params: KdfParams,
    salt: [u8; SALT_LEN],
    nonce: [u8; NONCE_LEN],
    plaintext_len: usize,
}

impl Header {
    fn encode(&self) -> [u8; HEADER_LEN] {
        let mut h = [0u8; HEADER_LEN];
        h[0..8].copy_from_slice(MAGIC);
        h[8..10].copy_from_slice(&VERSION.to_le_bytes());
        h[10] = 1;
        h[11] = 1;
        h[12..16].copy_from_slice(&self.params.memory_kib.to_le_bytes());
        h[16..20].copy_from_slice(&self.params.iterations.to_le_bytes());
        h[20..24].copy_from_slice(&self.params.lanes.to_le_bytes());
        h[24..40].copy_from_slice(&self.salt);
        h[40..64].copy_from_slice(&self.nonce);
        h[64..72].copy_from_slice(&(self.plaintext_len as u64).to_le_bytes());
        h
    }

    /// Validates everything checkable before spending time on key derivation.
    fn parse(file: &[u8]) -> Result<Header, VaultError> {
        if file.len() < MAGIC.len() || &file[..8] != MAGIC {
            return Err(VaultError::NotABackup);
        }
        if file.len() < HEADER_LEN + TAG_LEN {
            return Err(VaultError::Damaged);
        }
        fn bytes<const N: usize>(file: &[u8], at: usize) -> [u8; N] {
            let mut out = [0; N];
            out.copy_from_slice(&file[at..at + N]);
            out
        }
        if u16::from_le_bytes(bytes(file, 8)) != VERSION || file[10] != 1 || file[11] != 1 {
            return Err(VaultError::UnsupportedVersion);
        }
        let params = KdfParams {
            memory_kib: u32::from_le_bytes(bytes(file, 12)),
            iterations: u32::from_le_bytes(bytes(file, 16)),
            lanes: u32::from_le_bytes(bytes(file, 20)),
        };
        if !params.acceptable() {
            return Err(VaultError::Damaged);
        }
        let declared = u64::from_le_bytes(bytes(file, 64));
        if declared > MAX_PLAINTEXT as u64 {
            return Err(VaultError::TooLarge);
        }
        let plaintext_len = declared as usize;
        if file.len() != HEADER_LEN + plaintext_len + TAG_LEN {
            return Err(VaultError::Damaged);
        }
        Ok(Header { params, salt: bytes(file, 24), nonce: bytes(file, 40), plaintext_len })
    }
}

/// A successfully opened and validated backup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    pub data: AppData,
    pub created: DateTime,
}

/// Produces the bytes of a backup ZIP, then proves it can be opened again.
pub fn create<C: Crypto>(
    crypto: &C,
    passphrase: &str,
    data: &AppData,
    now: DateTime,
) -> Result<Vec<u8>, VaultError> {
    check_passphrase(passphrase)?;
    let mut salt = [0; SALT_LEN];
    let mut nonce = [0; NONCE_LEN];
    crypto.random(&mut salt).map_err(|_| VaultError::Crypto)?;
    crypto.random(&mut nonce).map_err(|_| VaultError::Crypto)?;
    // A broken random source must never produce a backup.
    if salt == [0; SALT_LEN] || nonce == [0; NONCE_LEN] {
        return Err(VaultError::Crypto);
    }
    let params = KdfParams::STANDARD;
    let key =
        crypto.derive_key(passphrase.as_bytes(), &salt, params).map_err(|_| VaultError::Crypto)?;

    let mut plain = codec::encode(data, now);
    if plain.len() > MAX_PLAINTEXT {
        crypto.wipe(&mut plain);
        return Err(VaultError::TooLarge);
    }
    let header = Header { params, salt, nonce, plaintext_len: plain.len() }.encode();
    let sealed = crypto.seal(&key, &nonce, &header, &plain);
    crypto.wipe(&mut plain);
    let sealed = sealed.map_err(|_| VaultError::Crypto)?;

    let mut container = Vec::with_capacity(HEADER_LEN + sealed.len());
    container.extend_from_slice(&header);
    container.extend_from_slice(&sealed);
    let archive = zip::write_single(ENTRY_NAME, &container)?;

    match open(crypto, passphrase, &archive) {
        Ok(check) if check.data == *data => Ok(archive),
        _ => Err(VaultError::VerificationFailed),
    }
}

/// Opens an untrusted file. Returns data only if every check passes.
pub fn open<C: Crypto>(crypto: &C, passphrase: &str, file: &[u8]) -> Result<Backup, VaultError> {
    if file.len() > MAX_FILE {
        return Err(VaultError::TooLarge);
    }
    if passphrase.len() > MAX_PASSPHRASE_BYTES {
        return Err(VaultError::WrongPassphraseOrTampered);
    }
    let container = zip::read_single(file, ENTRY_NAME, MAX_PLAINTEXT + HEADER_LEN + TAG_LEN)?;
    let header = Header::parse(container)?;
    let (aad, sealed) = container.split_at(HEADER_LEN);
    let key = crypto
        .derive_key(passphrase.as_bytes(), &header.salt, header.params)
        .map_err(|_| VaultError::Crypto)?;
    let plain = crypto
        .open(&key, &header.nonce, aad, sealed)
        .map_err(|_| VaultError::WrongPassphraseOrTampered)?;
    if plain.as_ref().len() != header.plaintext_len {
        return Err(VaultError::Damaged);
    }
    let (data, created) = codec::decode(plain.as_ref()).map_err(VaultError::BadContents)?;
    Ok(Backup { data, created })
}
