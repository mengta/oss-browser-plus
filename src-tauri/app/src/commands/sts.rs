use osb_core::{Envelope, ErrEnvelope};
use oss::http::{HttpClient, HttpConfig};
use ram_sts::sts::{assume_role, iso8601_now, signature_nonce, AssumeRoleRequest, StsCredentials};
use serde_json::Value;

fn text_of(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

fn credentials_of(args: &[Value]) -> Option<StsCredentials> {
    let auth = args
        .iter()
        .filter(|value| value.is_object())
        .find(|value| value.get("accessKeyId").is_some() || value.get("id").is_some())?;
    let access_key_id = text_of(auth, "accessKeyId").or_else(|| text_of(auth, "id"))?;
    let access_key_secret = text_of(auth, "accessKeySecret").or_else(|| text_of(auth, "secret"))?;
    let security_token = text_of(auth, "securityToken")
        .or_else(|| text_of(auth, "stoken"))
        .filter(|value| !value.is_empty());
    Some(StsCredentials {
        access_key_id,
        access_key_secret,
        security_token,
    })
}

fn endpoint_of(args: &[Value]) -> Option<String> {
    args.iter()
        .filter(|value| value.is_object())
        .find_map(|value| text_of(value, "endpoint"))
        .filter(|value| !value.is_empty())
}

fn seconds_of(args: &[Value]) -> Option<u32> {
    args.iter().find_map(|value| {
        value
            .as_u64()
            .map(|seconds| seconds as u32)
            .or_else(|| value.as_str().and_then(|text| text.parse::<u32>().ok()))
    })
}

#[tauri::command]
pub async fn sts_assume_role(args: Vec<Value>) -> Envelope<Value> {
    let Some(credentials) = credentials_of(&args) else {
        return Envelope::Err(ErrEnvelope::new("INVALID_ARG", "auth is required"));
    };
    let strings: Vec<String> = args
        .iter()
        .filter_map(|value| value.as_str().map(str::to_string))
        .collect();
    let role_arn = strings.first().cloned().unwrap_or_default();
    let policy = strings
        .get(1)
        .map(String::as_str)
        .filter(|value| !value.trim().is_empty());
    let seconds = seconds_of(&args);
    let endpoint = endpoint_of(&args);

    let client = match HttpClient::new(HttpConfig {
        retry_times: 0,
        ..HttpConfig::default()
    }) {
        Ok(client) => client,
        Err(error) => return Envelope::Err(ErrEnvelope::from_error(&error)),
    };
    let nonce = signature_nonce();
    let timestamp = iso8601_now();
    let request = AssumeRoleRequest {
        credentials: &credentials,
        role_arn: &role_arn,
        policy,
        duration_seconds: seconds,
        endpoint: endpoint.as_deref(),
        signature_nonce: &nonce,
        timestamp: &timestamp,
        session_name: "oss-browser-plus",
    };

    match assume_role(&client, &request).await {
        Ok(data) => Envelope::ok(data),
        Err(error) => {
            let mut envelope =
                ErrEnvelope::new(&error.code, &error.message).with_status_code(error.status_code);
            if let Some(request_id) = error.request_id {
                envelope = envelope.with_request_id(request_id);
            }
            Envelope::Err(envelope)
        }
    }
}
