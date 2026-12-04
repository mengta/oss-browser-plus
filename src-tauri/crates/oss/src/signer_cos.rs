use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use hmac::{Hmac, Mac};
use osb_core::AppError;
use sha1::Sha1;

use crate::client::OssCredentials;
use crate::provider::ProviderKind;
use crate::signer::{hex_lower, RequestSigner, SignContext, SignOutput};
use crate::signer_v1::percent_encode_component;

type HmacSha1 = Hmac<Sha1>;

fn sha1_hex(data: &[u8]) -> String {
    use sha1::Digest;
    hex_lower(&Sha1::digest(data))
}

fn hmac_sha1_hex(key: &[u8], data: &[u8]) -> String {
    let mut mac = HmacSha1::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(data);
    hex_lower(&mac.finalize().into_bytes())
}

fn now_secs() -> Result<u64, AppError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .map_err(|error| AppError::Internal(error.to_string()))
}

fn sorted_query(query: &BTreeMap<String, String>) -> String {
    query
        .iter()
        .map(|(key, value)| {
            let encoded_key = percent_encode_component(&key.to_ascii_lowercase());
            let encoded_value = percent_encode_component(value);
            format!("{encoded_key}={encoded_value}")
        })
        .collect::<Vec<_>>()
        .join("&")
}

fn signed_headers(headers: &BTreeMap<String, String>, host: &str) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = headers
        .iter()
        .filter(|(name, _)| {
            let lower = name.to_ascii_lowercase();
            lower != "authorization" && !lower.starts_with("q-")
        })
        .map(|(name, value)| (name.to_ascii_lowercase(), value.trim().to_string()))
        .collect();
    pairs.push(("host".to_string(), host.to_string()));
    pairs.sort_by(|left, right| left.0.cmp(&right.0));
    pairs.dedup_by(|left, right| left.0 == right.0);
    pairs
}

fn http_headers(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(name, value)| {
            format!(
                "{}={}",
                percent_encode_component(name),
                percent_encode_component(value)
            )
        })
        .collect::<Vec<_>>()
        .join("&")
}

fn authorization(
    credentials: &OssCredentials,
    method: &str,
    path: &str,
    query: &str,
    pairs: &[(String, String)],
    sign_time: &str,
    key_time: &str,
) -> String {
    let sign_key = hmac_sha1_hex(
        credentials.access_key_secret.as_bytes(),
        key_time.as_bytes(),
    );
    let http_string = format!(
        "{}\n{}\n{}\n{}\n",
        method.to_ascii_lowercase(),
        if path.is_empty() { "/" } else { path },
        query,
        http_headers(pairs)
    );
    let string_to_sign = format!(
        "sha1\n{}\n{}\n",
        sign_time,
        sha1_hex(http_string.as_bytes())
    );
    let signature = hmac_sha1_hex(sign_key.as_bytes(), string_to_sign.as_bytes());
    let header_list = pairs
        .iter()
        .map(|(name, _)| percent_encode_component(name))
        .collect::<Vec<_>>()
        .join(";");
    let url_list = sorted_query_keys_from_str(query);
    format!(
        "q-sign-algorithm=sha1&q-ak={}&q-sign-time={}&q-key-time={}&q-header-list={}&q-url-param-list={}&q-signature={}",
        credentials.access_key_id, sign_time, key_time, header_list, url_list, signature
    )
}

fn sorted_query_keys_from_str(query: &str) -> String {
    if query.is_empty() {
        return String::new();
    }
    let mut keys: Vec<String> = query
        .split('&')
        .filter_map(|pair| pair.split('=').next())
        .map(|key| key.to_string())
        .collect();
    keys.sort();
    keys.join(";")
}

impl RequestSigner for SignerCos {
    fn provider(&self) -> ProviderKind {
        ProviderKind::TencentCos
    }

    fn sign(
        &self,
        credentials: &OssCredentials,
        ctx: &SignContext<'_>,
    ) -> Result<SignOutput, AppError> {
        let now = now_secs()?;
        let sign_time = format!("{now};{}", now + 3600);
        let key_time = sign_time.clone();
        let pairs = signed_headers(ctx.headers, ctx.host);
        let query = sorted_query(ctx.query);
        let auth = authorization(
            credentials,
            ctx.method,
            ctx.path,
            &query,
            &pairs,
            &sign_time,
            &key_time,
        );
        let mut output = SignOutput::default();
        output
            .headers
            .insert("Authorization".to_string(), auth.clone());
        output.authorization = Some(auth);
        Ok(output)
    }

    fn presign(
        &self,
        credentials: &OssCredentials,
        ctx: &SignContext<'_>,
        expires_secs: u64,
    ) -> Result<String, AppError> {
        let now = now_secs()?;
        let sign_time = format!("{now};{}", now + expires_secs);
        let key_time = sign_time.clone();
        let pairs = vec![("host".to_string(), ctx.host.to_string())];
        let business_query = sorted_query(ctx.query);
        let auth = authorization(
            credentials,
            "GET",
            ctx.path,
            &business_query,
            &pairs,
            &sign_time,
            &key_time,
        );
        let mut url = format!(
            "{}://{}{}",
            ctx.scheme,
            ctx.host,
            if ctx.path.is_empty() { "/" } else { ctx.path }
        );
        let mut sep = '?';
        if !business_query.is_empty() {
            url.push(sep);
            url.push_str(&business_query);
            sep = '&';
        }
        url.push(sep);
        url.push_str(&auth);
        Ok(url)
    }
}

pub struct SignerCos;
