use std::collections::BTreeMap;

use osb_core::AppError;

use crate::client::OssCredentials;
use crate::provider::ProviderKind;
use crate::signer_cos::SignerCos;
use crate::signer_s3_v4::SignerS3V4;
use crate::signer_v1::{sign as sign_v1, SignInput};

#[derive(Debug, Clone, Copy)]
pub struct SignContext<'a> {
    pub method: &'a str,
    pub scheme: &'a str,
    pub host: &'a str,
    pub path: &'a str,
    pub query: &'a BTreeMap<String, String>,
    pub headers: &'a BTreeMap<String, String>,
    pub body: Option<&'a [u8]>,
    pub region: &'a str,
    pub bucket: Option<&'a str>,
    pub key: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SignOutput {
    pub headers: BTreeMap<String, String>,
    pub query: BTreeMap<String, String>,
    pub authorization: Option<String>,
}

pub trait RequestSigner: Send + Sync {
    fn provider(&self) -> ProviderKind;

    fn sign(
        &self,
        credentials: &OssCredentials,
        ctx: &SignContext<'_>,
    ) -> Result<SignOutput, AppError>;

    fn presign(
        &self,
        credentials: &OssCredentials,
        ctx: &SignContext<'_>,
        expires_secs: u64,
    ) -> Result<String, AppError>;
}

pub struct SignerV1;

impl RequestSigner for SignerV1 {
    fn provider(&self) -> ProviderKind {
        ProviderKind::AliyunOss
    }

    fn sign(
        &self,
        credentials: &OssCredentials,
        ctx: &SignContext<'_>,
    ) -> Result<SignOutput, AppError> {
        let mut resource_path = String::from("/");
        if let Some(bucket) = ctx.bucket {
            resource_path.push_str(bucket);
            resource_path.push('/');
        }
        if let Some(key) = ctx.key {
            resource_path.push_str(key.trim_start_matches('/'));
        }
        let signed = sign_v1(&SignInput {
            method: ctx.method,
            resource_path: &resource_path,
            headers: ctx.headers,
            parameters: ctx.query,
            expires: None,
            access_key_id: &credentials.access_key_id,
            access_key_secret: &credentials.access_key_secret,
        });
        let mut output = SignOutput::default();
        output
            .headers
            .insert("Authorization".to_string(), signed.authorization.clone());
        output.authorization = Some(signed.authorization);
        Ok(output)
    }

    fn presign(
        &self,
        _credentials: &OssCredentials,
        _ctx: &SignContext<'_>,
        _expires_secs: u64,
    ) -> Result<String, AppError> {
        Err(AppError::Unavailable(
            "OSS presign is handled by sign.rs".to_string(),
        ))
    }
}

static SIGNER_V1: SignerV1 = SignerV1;
static SIGNER_COS: SignerCos = SignerCos;
static SIGNER_S3: SignerS3V4 = SignerS3V4;

pub fn signer_for(provider: ProviderKind) -> &'static dyn RequestSigner {
    match provider {
        ProviderKind::AliyunOss => &SIGNER_V1,
        ProviderKind::TencentCos => &SIGNER_COS,
        ProviderKind::AwsS3 => &SIGNER_S3,
    }
}

pub fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}
