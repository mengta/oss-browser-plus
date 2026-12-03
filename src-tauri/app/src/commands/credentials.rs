use std::path::Path;
use std::sync::Arc;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use credential::dek::DekManager;
use credential::gcm;
use credential::keyring::{KeyringProtector, SecretProtector};
use credential::legacy::{legacy_cipher, legacy_decipher, LEGACY_DEFAULT_KEY};
use media_server::sync_endpoint::SyncHandler;
use osb_core::{AppError, Envelope};
use serde_json::{json, Value};
use storage::dek_slot::FileDekSlot;
use tauri::{AppHandle, Manager};

#[derive(Clone)]
pub struct CredentialRuntime {
    dek: Arc<DekManager>,
    protector: Arc<dyn SecretProtector>,
}

impl CredentialRuntime {
    pub fn new(slot_path: &Path) -> Self {
        let protector: Arc<dyn SecretProtector> = Arc::new(KeyringProtector::new());
        let dek = Arc::new(DekManager::new(
            Box::new(KeyringProtector::new()),
            Box::new(FileDekSlot::new(slot_path)),
        ));
        Self { dek, protector }
    }

    pub fn dek(&self) -> &DekManager {
        &self.dek
    }

    pub fn protector(&self) -> &dyn SecretProtector {
        self.protector.as_ref()
    }
}

fn arg_text(args: &[Value], index: usize) -> Option<String> {
    args.get(index).and_then(Value::as_str).map(str::to_string)
}

fn legacy_key(value: Option<&str>) -> Option<Vec<u8>> {
    match value {
        None | Some("") => Some(LEGACY_DEFAULT_KEY.to_vec()),
        Some(text) => BASE64.decode(text).ok(),
    }
}

fn optional(value: Option<String>) -> Envelope<Option<String>> {
    Envelope::ok(value)
}

#[tauri::command]
pub fn credentials_is_available(app: AppHandle, args: Vec<Value>) -> Envelope<bool> {
    let _ = args;
    Envelope::ok(app.state::<CredentialRuntime>().protector().is_available())
}

#[tauri::command]
pub async fn credentials_is_available_async(app: AppHandle, args: Vec<Value>) -> Envelope<bool> {
    let _ = args;
    let runtime = app.state::<CredentialRuntime>().inner().clone();
    Envelope::ok(runtime.protector().is_available())
}

#[tauri::command]
pub fn credentials_protect(app: AppHandle, args: Vec<Value>) -> Envelope<Option<String>> {
    let runtime = app.state::<CredentialRuntime>();
    optional(arg_text(&args, 0).and_then(|plain| runtime.protector().protect(&plain)))
}

#[tauri::command]
pub fn credentials_release(app: AppHandle, args: Vec<Value>) -> Envelope<Option<String>> {
    let runtime = app.state::<CredentialRuntime>();
    optional(arg_text(&args, 0).and_then(|protected| runtime.protector().release(&protected)))
}

#[tauri::command]
pub fn credentials_aes_gcm_encrypt(args: Vec<Value>) -> Envelope<Option<String>> {
    let key = arg_text(&args, 0);
    let plain = arg_text(&args, 1);
    optional(match (key, plain) {
        (Some(key), Some(plain)) => gcm::gcm_encrypt_b64(&key, &plain),
        _ => None,
    })
}

#[tauri::command]
pub fn credentials_aes_gcm_decrypt(args: Vec<Value>) -> Envelope<Option<String>> {
    let key = arg_text(&args, 0);
    let cipher = arg_text(&args, 1);
    optional(match (key, cipher) {
        (Some(key), Some(cipher)) => gcm::gcm_decrypt_b64(&key, &cipher),
        _ => None,
    })
}

#[tauri::command]
pub fn credentials_legacy_cipher(args: Vec<Value>) -> Envelope<Option<String>> {
    let plain = arg_text(&args, 0);
    let key = legacy_key(arg_text(&args, 1).as_deref());
    let algorithm = arg_text(&args, 2);
    optional(match (plain, key) {
        (Some(plain), Some(key)) => legacy_cipher(&plain, &key, algorithm.as_deref()),
        _ => None,
    })
}

#[tauri::command]
pub fn credentials_legacy_decipher(args: Vec<Value>) -> Envelope<Option<String>> {
    let cipher = arg_text(&args, 0);
    let key = legacy_key(arg_text(&args, 1).as_deref());
    let algorithm = arg_text(&args, 2);
    optional(match (cipher, key) {
        (Some(cipher), Some(key)) => legacy_decipher(&cipher, &key, algorithm.as_deref()),
        _ => None,
    })
}

#[tauri::command]
pub fn credentials_dek_state(app: AppHandle, args: Vec<Value>) -> Envelope<Value> {
    let _ = args;
    let runtime = app.state::<CredentialRuntime>();
    let manager = runtime.dek();
    manager.dek();
    let state = manager.state();
    Envelope::ok(json!({
        "available": state.available,
        "protected": state.protected,
        "degradeReason": state.degrade_reason
    }))
}
fn sync_args(body: &[u8]) -> Vec<Value> {
    let value: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    value
        .get("args")
        .and_then(Value::as_array)
        .cloned()
        .or_else(|| value.as_array().cloned())
        .unwrap_or_default()
}

fn option_value(value: Option<String>) -> Value {
    value.map(Value::String).unwrap_or(Value::Null)
}

#[derive(Clone)]
pub struct CredentialSyncHandler {
    runtime: CredentialRuntime,
}

impl CredentialSyncHandler {
    pub fn new(runtime: CredentialRuntime) -> Self {
        Self { runtime }
    }
}

impl SyncHandler for CredentialSyncHandler {
    fn handle(&self, domain: &str, method: &str, body: &[u8]) -> Result<Value, AppError> {
        if domain != "credentials" {
            return Err(AppError::Unavailable(format!("{domain}.{method}")));
        }
        let args = sync_args(body);
        let text = |index: usize| -> Option<String> {
            args.get(index).and_then(Value::as_str).map(str::to_string)
        };
        let protector = self.runtime.protector();

        let value = match method {
            "isAvailable" => Value::Bool(protector.is_available()),
            "protect" => option_value(text(0).and_then(|plain| protector.protect(&plain))),
            "release" => option_value(text(0).and_then(|protected| protector.release(&protected))),
            "aesGcmEncrypt" => match (text(0), text(1)) {
                (Some(key), Some(plain)) => option_value(gcm::gcm_encrypt_b64(&key, &plain)),
                _ => Value::Null,
            },
            "aesGcmDecrypt" => match (text(0), text(1)) {
                (Some(key), Some(cipher)) => option_value(gcm::gcm_decrypt_b64(&key, &cipher)),
                _ => Value::Null,
            },
            "legacyCipher" => {
                let plain = text(0);
                let key = legacy_key(text(1).as_deref());
                let algorithm = text(2);
                match (plain, key) {
                    (Some(plain), Some(key)) => {
                        option_value(legacy_cipher(&plain, &key, algorithm.as_deref()))
                    }
                    _ => Value::Null,
                }
            }
            "legacyDecipher" => {
                let cipher = text(0);
                let key = legacy_key(text(1).as_deref());
                let algorithm = text(2);
                match (cipher, key) {
                    (Some(cipher), Some(key)) => {
                        option_value(legacy_decipher(&cipher, &key, algorithm.as_deref()))
                    }
                    _ => Value::Null,
                }
            }
            _ => return Err(AppError::Unavailable(format!("credentials.{method}"))),
        };
        Ok(value)
    }
}
