use std::collections::BTreeMap;
use std::time::SystemTime;

use osb_core::AppError;

use crate::endpoint::{build_path, build_url, canonical_resource, host, EndpointConfig};
use crate::http::{status_error, HttpClient, OssRequest, OssResponse, REQUEST_PAYER_HEADER};
use crate::provider::ProviderKind;
use crate::signer::{signer_for, SignContext};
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
    provider: ProviderKind,
}

impl OssClient {
    pub fn new(http: HttpClient, credentials: OssCredentials, endpoint: EndpointConfig) -> Self {
        Self {
            http,
            credentials,
            endpoint,
            provider: ProviderKind::AliyunOss,
        }
    }

    pub fn with_provider(
        http: HttpClient,
        credentials: OssCredentials,
        endpoint: EndpointConfig,
        provider: ProviderKind,
    ) -> Self {
        Self {
            http,
            credentials,
            endpoint: endpoint.with_provider(provider),
            provider,
        }
    }

    pub fn provider(&self) -> ProviderKind {
        self.provider
    }

    pub fn endpoint(&self) -> &EndpointConfig {
        &self.endpoint
    }

    pub fn credentials(&self) -> &OssCredentials {
        &self.credentials
    }

    pub fn for_bucket(&self, bucket: &str) -> Self {
        let mut endpoint = self.endpoint.clone().with_bucket(bucket);
        // S3 通配符证书不覆盖含点 Bucket，自动退回 path-style 保证 TLS 可用。
        if matches!(self.provider, ProviderKind::AwsS3) && bucket.contains('.') {
            endpoint = endpoint.with_path_style(true);
        }
        Self {
            http: self.http.clone(),
            credentials: self.credentials.clone(),
            endpoint,
            provider: self.provider,
        }
    }

    pub(crate) fn clone_with_endpoint(&self, endpoint: EndpointConfig) -> Self {
        Self {
            http: self.http.clone(),
            credentials: self.credentials.clone(),
            endpoint,
            provider: self.provider,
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
        if self.provider.is_aliyun() {
            return self
                .request_v1(method, key, subresources, headers, body)
                .await;
        }

        let retry_body = body.clone();
        let response = self
            .request_signed(method, key, subresources, headers, body)
            .await?;
        if let Some(corrected) = self.corrected_client(&response) {
            return corrected
                .request_signed(method, key, subresources, BTreeMap::new(), retry_body)
                .await;
        }
        Ok(response)
    }

    /// OSS V1 请求路径：保持升级前的头注入、签名和 URL 构造顺序完全不变。
    async fn request_v1(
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

    async fn request_signed(
        &self,
        method: &str,
        key: Option<&str>,
        subresources: &BTreeMap<String, String>,
        headers: BTreeMap<String, String>,
        body: Option<Vec<u8>>,
    ) -> Result<OssResponse, AppError> {
        let mut all_headers = headers;
        if matches!(self.provider, ProviderKind::TencentCos) {
            all_headers.insert(
                self.provider.date_header().to_string(),
                httpdate::fmt_http_date(SystemTime::now()),
            );
        }
        if let Some(token) = &self.credentials.security_token {
            all_headers.insert(
                self.provider.security_token_header().to_string(),
                token.clone(),
            );
        }
        if self.http.config().request_payer {
            if let Some(header) = self.provider.request_payer_header() {
                all_headers.insert(header.to_string(), "requester".to_string());
            }
        }

        let request_host = host(&self.endpoint);
        let path = build_path(&self.endpoint, key);
        let scheme = if self.endpoint.secure {
            "https"
        } else {
            "http"
        };
        let region = self
            .endpoint
            .region
            .clone()
            .or_else(|| self.provider.region_from_endpoint(&self.endpoint.endpoint))
            .unwrap_or_else(|| self.provider.default_region().to_string());

        let signed = signer_for(self.provider).sign(
            &self.credentials,
            &SignContext {
                method,
                scheme,
                host: &request_host,
                path: &path,
                query: subresources,
                headers: &all_headers,
                body: body.as_deref(),
                region: &region,
                bucket: self.endpoint.bucket.as_deref(),
                key,
            },
        )?;

        for (name, value) in signed.headers {
            all_headers.insert(name, value);
        }
        let mut query = subresources.clone();
        for (name, value) in signed.query {
            query.insert(name, value);
        }

        let url = build_url(&self.endpoint, key, &query);
        let mut request = OssRequest::new(method, url);
        if let Some(body) = body {
            request = request.with_body(body);
        }
        for (name, value) in all_headers {
            request = request.with_header(name, value);
        }
        self.http.send(request).await
    }

    /// 仅 S3/COS：301/PermanentRedirect 时用响应区域头校正一次；OSS 返回 None。
    pub(crate) fn corrected_client(&self, response: &OssResponse) -> Option<Self> {
        if self.provider.is_aliyun() {
            return None;
        }
        let header = self.provider.bucket_region_header()?;
        let region = response.headers.get(header)?.trim();
        if region.is_empty() {
            return None;
        }
        let current = self
            .endpoint
            .region
            .clone()
            .or_else(|| self.provider.region_from_endpoint(&self.endpoint.endpoint));
        if current.as_deref() == Some(region) {
            return None;
        }
        if !matches!(response.status, 301 | 400 | 403) {
            return None;
        }
        let endpoint = if self.endpoint.custom_domain.is_some() {
            self.endpoint.clone().with_region(region)
        } else {
            let base = self.provider.region_endpoint(region);
            let mut next = self.endpoint.clone();
            next.endpoint = base;
            next.region = Some(region.to_string());
            next
        };
        Some(self.clone_with_endpoint(endpoint))
    }
}

pub fn ensure_success(response: &OssResponse) -> Result<(), AppError> {
    match status_error(response) {
        Some(error) => Err(error),
        None => Ok(()),
    }
}
