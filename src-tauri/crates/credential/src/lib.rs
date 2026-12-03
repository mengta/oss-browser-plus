//! 凭证原语：AES-256-GCM、legacy EVP_BytesToKey、系统 keyring、信封四形态与 DEK 生命周期（RT B1-101~105）。
pub mod dek;
pub mod envelope;
pub mod gcm;
pub mod keyring;
pub mod legacy;

pub use dek::{DekManager, DekSlotStore, DekState, MemoryDekSlot};
pub use envelope::{decode, encode, encode_legacy, Decoded, Format};
pub use gcm::{gcm_decrypt, gcm_decrypt_b64, gcm_encrypt, gcm_encrypt_b64, gcm_encrypt_with_iv};
pub use keyring::{KeyringProtector, SecretProtector};
pub use legacy::{legacy_cipher, legacy_decipher, LEGACY_DEFAULT_ALGORITHM, LEGACY_DEFAULT_KEY};
