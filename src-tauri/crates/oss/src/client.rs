use std::collections::BTreeMap;
use std::time::SystemTime;

use osb_core::AppError;

use crate::endpoint::{build_url, canonical_resource, EndpointConfig};
use crate::http::{status_error, HttpClient, OssRequest, OssResponse, REQUEST_PAYER_HEADER};
use crate::signer_v1::{sign, SignInput};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OssCredentials {
    pub access_key_id: String,
    pub access_key_secret: String,
    pub security_token: Option<String>,
}

impl OssCredentials {
    pub fn new(access_key_id: impl Into<String>, access_key_secret: impl Into<String>) -> Self {
        Self {
            access_key_id: access_key_id.into(),
            access_key_secret: access_key_secret.into(),
            security_token: None,
        }
    }

    pub fn with_security_token(mut self, token: impl Into<String>) -> Self {
        self.security_token = Some(token.into());
        self
    }
}

pub struct OssClient {
    http: HttpClient,
    credentials: OssCredentials,
    endpoint: EndpointConfig,
}

impl OssClient {
    pub fn new(http: HttpClient, credentials: OssCredentials, endpoint: EndpointConfig) -> Self {
        Self {
            http,
            credentials,
            endpoint,
        }
    }

    pub fn endpoint(&self) -> &EndpointConfig {
        &self.endpoint
    }

    pub fn credentials(&self) -> &OssCredentials {
        &self.credentials
    }

    pub fn for_bucket(&self, bucket: &str) -> Self {
        Self {
            http: self.http.clone(),
            credentials: self.credentials.clone(),
            endpoint: self.endpoint.clone().with_bucket(bucket),
        }
    }

    pub(crate) fn clone_with_endpoint(&self, endpoint: EndpointConfig) -> Self {
        Self {
            http: self.http.clone(),
            credentials: self.credentials.clone(),
            endpoint,
        }
    }

    pub async fn request(
        &self,
        method: &str,
        key: Option<&str>,
        subresources: &BTreeMap<String, String>,
        headers: BTreeMap<String, String>,
        body: Option<Vec<u8>>,
    ) -> Result<OssResponse, AppError> {
        let mut all_headers = headers;
        all_headers.insert(
            "x-oss-date".to_string(),
            httpdate::fmt_http_date(SystemTime::now()),
        );
        if let Some(token) = &self.credentials.security_token {
            all_headers.insert("x-oss-security-token".to_string(), token.clone());
        }
        // 请求者付费头必须参与 V1 签名，否则 OSS 会返回 403 SignatureDoesNotMatch。
        if self.http.config().request_payer {
            all_headers.insert(REQUEST_PAYER_HEADER.to_string(), "requester".to_string());
        }

        let resource_path = canonical_resource(&self.endpoint, key);
        let signed = sign(&SignInput {
            method,
            resource_path: &resource_path,
            headers: &all_headers,
            parameters: subresources,
            expires: None,
            access_key_id: &self.credentials.access_key_id,
            access_key_secret: &self.credentials.access_key_secret,
        });
        all_headers.insert("Authorization".to_string(), signed.authorization);

        let url = build_url(&self.endpoint, key, subresources);
        let mut request = OssRequest::new(method, url);
        if let Some(body) = body {
            request = request.with_body(body);
        }
        for (name, value) in all_headers {
            request = request.with_header(name, value);
        }
        self.http.send(request).await
    }
}

pub fn ensure_success(response: &OssResponse) -> Result<(), AppError> {
    match status_error(response) {
        Some(error) => Err(error),
        None => Ok(()),
    }
}
