use std::collections::BTreeMap;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use hmac::{Hmac, Mac};
use sha1::Sha1;

type HmacSha1 = Hmac<Sha1>;

pub const OSS_HEADER_PREFIX: &str = "x-oss-";

#[derive(Debug, Clone, Copy)]
pub struct SignInput<'a> {
    pub method: &'a str,
    pub resource_path: &'a str,
    pub headers: &'a BTreeMap<String, String>,
    pub parameters: &'a BTreeMap<String, String>,
    pub expires: Option<&'a str>,
    pub access_key_id: &'a str,
    pub access_key_secret: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedHeaders {
    pub canonical_string: String,
    pub signature: String,
    pub authorization: String,
}

pub fn lowercase_headers(headers: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    headers
        .iter()
        .map(|(key, value)| (key.to_ascii_lowercase(), value.clone()))
        .collect()
}

/// OSS V1 参与签名的子资源集合（其余普通查询参数如 prefix/marker/max-keys 不参与签名）。
pub const SUBRESOURCES: &[&str] = &[
    "acl",
    "uploads",
    "uploadId",
    "partNumber",
    "delete",
    "restore",
    "symlink",
    "cname",
    "location",
    "lifecycle",
    "versioning",
    "versions",
    "versionId",
    "website",
    "cors",
    "logging",
    "tagging",
    "policy",
    "objectMeta",
    "requestPayment",
    "inventory",
    "replication",
    "encryption",
    "referer",
    "transferAcceleration",
    "worm",
    "wormId",
    "bucketInfo",
    "stat",
    "meta",
    "append",
    "position",
    "security-token",
    "x-oss-process",
];

pub fn is_subresource(key: &str) -> bool {
    SUBRESOURCES
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(key))
}

pub fn build_canonicalized_resource(
    resource_path: &str,
    parameters: &BTreeMap<String, String>,
) -> String {
    let mut out = resource_path.to_string();
    let mut separator = '?';
    for (key, value) in parameters {
        // 仅子资源参与 V1 CanonicalResource；普通查询参数忽略。
        if !is_subresource(key) {
            continue;
        }
        out.push(separator);
        out.push_str(key);
        if !value.is_empty() {
            out.push('=');
            out.push_str(value);
        }
        separator = '&';
    }
    out
}

pub fn build_canonical_string(input: &SignInput<'_>) -> String {
    let headers = lowercase_headers(input.headers);
    let content_md5 = headers.get("content-md5").cloned().unwrap_or_default();
    let content_type = headers.get("content-type").cloned().unwrap_or_default();
    let date = input
        .expires
        .map(str::to_string)
        .or_else(|| headers.get("x-oss-date").cloned())
        .unwrap_or_default();

    let mut lines: Vec<String> = vec![
        input.method.to_ascii_uppercase(),
        content_md5,
        content_type,
        date,
    ];
    for (key, value) in &headers {
        if key.starts_with(OSS_HEADER_PREFIX) {
            lines.push(format!("{key}:{}", value.trim()));
        }
    }
    lines.push(build_canonicalized_resource(
        input.resource_path,
        input.parameters,
    ));
    lines.join("\n")
}

pub fn compute_signature(access_key_secret: &str, canonical_string: &str) -> String {
    let mut mac = HmacSha1::new_from_slice(access_key_secret.as_bytes())
        .expect("HMAC accepts any key length");
    mac.update(canonical_string.as_bytes());
    BASE64.encode(mac.finalize().into_bytes())
}

pub fn authorization(access_key_id: &str, signature: &str) -> String {
    format!("OSS {access_key_id}:{signature}")
}

pub fn sign(input: &SignInput<'_>) -> SignedHeaders {
    let canonical_string = build_canonical_string(input);
    let signature = compute_signature(input.access_key_secret, &canonical_string);
    SignedHeaders {
        authorization: authorization(input.access_key_id, &signature),
        canonical_string,
        signature,
    }
}

pub fn percent_encode_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char);
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

pub fn percent_encode_path(path: &str) -> String {
    path.split('/')
        .map(percent_encode_component)
        .collect::<Vec<_>>()
        .join("/")
}
