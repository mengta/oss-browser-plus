use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use hmac::{Hmac, Mac};
use osb_core::AppError;
use sha2::{Digest, Sha256};

use crate::client::OssCredentials;
use crate::provider::ProviderKind;
use crate::signer::{hex_lower, RequestSigner, SignContext, SignOutput};
use crate::signer_v1::percent_encode_component;

type HmacSha256 = Hmac<Sha256>;

pub struct SignerS3V4;

fn sha256_hex(data: &[u8]) -> String {
    hex_lower(&Sha256::digest(data))
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

fn now_secs() -> Result<u64, AppError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .map_err(|error| AppError::Internal(error.to_string()))
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 {
        z / 146097
    } else {
        (z - 146096) / 146097
    };
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    (year, month as u32, day as u32)
}

fn amz_now() -> Result<(String, String), AppError> {
    let secs = now_secs()? as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    let date_stamp = format!("{year:04}{month:02}{day:02}");
    let amz_date = format!("{date_stamp}T{hour:02}{minute:02}{second:02}Z");
    Ok((date_stamp, amz_date))
}

fn canonical_query(params: &BTreeMap<String, String>) -> String {
    let mut pairs: Vec<(String, String)> = params
        .iter()
        .map(|(key, value)| {
            (
                percent_encode_component(key),
                percent_encode_component(value),
            )
        })
        .collect();
    pairs.sort_by(|left, right| left.0.cmp(&right.0));
    pairs
        .into_iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("&")
}

fn signed_header_pairs(
    ctx: &SignContext<'_>,
    date: &str,
    payload_hash: &str,
    token: Option<&str>,
) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = ctx
        .headers
        .iter()
        .filter(|(name, _)| !name.eq_ignore_ascii_case("authorization"))
        .map(|(name, value)| (name.to_ascii_lowercase(), value.trim().to_string()))
        .collect();
    pairs.push(("host".to_string(), ctx.host.to_string()));
    pairs.push(("x-amz-content-sha256".to_string(), payload_hash.to_string()));
    pairs.push(("x-amz-date".to_string(), date.to_string()));
    if let Some(token) = token {
        pairs.push(("x-amz-security-token".to_string(), token.to_string()));
    }
    pairs.sort_by(|left, right| left.0.cmp(&right.0));
    pairs.dedup_by(|left, right| left.0 == right.0);
    pairs
}

fn canonical_headers(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(name, value)| format!("{name}:{}\n", value.trim()))
        .collect::<Vec<_>>()
        .join("")
}

fn signing_key(secret: &str, date_stamp: &str, region: &str) -> Vec<u8> {
    let k_date = hmac_sha256(format!("AWS4{secret}").as_bytes(), date_stamp.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, b"s3");
    hmac_sha256(&k_service, b"aws4_request")
}

fn canonical_request(
    method: &str,
    path: &str,
    query: &str,
    headers: &str,
    signed_headers: &str,
    payload_hash: &str,
) -> String {
    format!(
        "{method}\n{}\n{query}\n{headers}\n{signed_headers}\n{payload_hash}",
        if path.is_empty() { "/" } else { path }
    )
}

impl RequestSigner for SignerS3V4 {
    fn provider(&self) -> ProviderKind {
        ProviderKind::AwsS3
    }

    fn sign(
        &self,
        credentials: &OssCredentials,
        ctx: &SignContext<'_>,
    ) -> Result<SignOutput, AppError> {
        let (date_stamp, amz_date) = amz_now()?;
        let payload_hash = sha256_hex(ctx.body.unwrap_or(b""));
        let token = credentials.security_token.as_deref();
        let pairs = signed_header_pairs(ctx, &amz_date, &payload_hash, token);
        let signed_headers = pairs
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>()
            .join(";");
        let query = canonical_query(ctx.query);
        let canon_headers = canonical_headers(&pairs);
        let request = canonical_request(
            &ctx.method.to_ascii_uppercase(),
            ctx.path,
            &query,
            &canon_headers,
            &signed_headers,
            &payload_hash,
        );
        let region = if ctx.region.is_empty() {
            ProviderKind::AwsS3.default_region()
        } else {
            ctx.region
        };
        let scope = format!("{date_stamp}/{region}/s3/aws4_request");
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
            sha256_hex(request.as_bytes())
        );
        let key = signing_key(&credentials.access_key_secret, &date_stamp, region);
        let signature = hex_lower(&hmac_sha256(&key, string_to_sign.as_bytes()));
        let authorization = format!(
            "AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders={}, Signature={}",
            credentials.access_key_id, scope, signed_headers, signature
        );

        let mut output = SignOutput::default();
        output
            .headers
            .insert("x-amz-content-sha256".to_string(), payload_hash);
        output.headers.insert("x-amz-date".to_string(), amz_date);
        if let Some(token) = token {
            output
                .headers
                .insert("x-amz-security-token".to_string(), token.to_string());
        }
        output
            .headers
            .insert("Authorization".to_string(), authorization.clone());
        output.authorization = Some(authorization);
        Ok(output)
    }

    fn presign(
        &self,
        credentials: &OssCredentials,
        ctx: &SignContext<'_>,
        expires_secs: u64,
    ) -> Result<String, AppError> {
        let (date_stamp, amz_date) = amz_now()?;
        let region = if ctx.region.is_empty() {
            ProviderKind::AwsS3.default_region()
        } else {
            ctx.region
        };
        let scope = format!("{date_stamp}/{region}/s3/aws4_request");
        let mut params = ctx.query.clone();
        params.insert(
            "X-Amz-Algorithm".to_string(),
            "AWS4-HMAC-SHA256".to_string(),
        );
        params.insert(
            "X-Amz-Credential".to_string(),
            format!("{}/{}", credentials.access_key_id, scope),
        );
        params.insert("X-Amz-Date".to_string(), amz_date.clone());
        params.insert("X-Amz-Expires".to_string(), expires_secs.to_string());
        params.insert("X-Amz-SignedHeaders".to_string(), "host".to_string());
        if let Some(token) = &credentials.security_token {
            params.insert("X-Amz-Security-Token".to_string(), token.clone());
        }
        let query = canonical_query(&params);
        let headers = format!("host:{}\n", ctx.host);
        let request = canonical_request(
            "GET",
            ctx.path,
            &query,
            &headers,
            "host",
            "UNSIGNED-PAYLOAD",
        );
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
            sha256_hex(request.as_bytes())
        );
        let key = signing_key(&credentials.access_key_secret, &date_stamp, region);
        let signature = hex_lower(&hmac_sha256(&key, string_to_sign.as_bytes()));
        params.insert("X-Amz-Signature".to_string(), signature);
        Ok(format!(
            "{}://{}{}?{}",
            ctx.scheme,
            ctx.host,
            if ctx.path.is_empty() { "/" } else { ctx.path },
            canonical_query(&params)
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_date_formats_epoch() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19723), (2024, 1, 1));
    }
}
