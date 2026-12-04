use std::collections::BTreeMap;
use std::time::Duration;

use osb_core::AppError;
use reqwest::Method;
use serde::Serialize;

pub const REQUEST_PAYER_HEADER: &str = "x-oss-request-payer";
pub const REQUEST_ID_HEADER: &str = "x-oss-request-id";
pub const EC_CODE_HEADER: &str = "x-oss-ec";
pub const HOST_ID_HEADER: &str = "x-oss-host-id";

const REQUEST_ID_HEADERS: [&str; 3] = ["x-oss-request-id", "x-cos-request-id", "x-amz-request-id"];
const EC_CODE_HEADERS: [&str; 2] = ["x-oss-ec", "x-cos-ec"];
const HOST_ID_HEADERS: [&str; 2] = ["x-oss-host-id", "x-cos-host-id"];

fn first_header(headers: &BTreeMap<String, String>, names: &[&str]) -> Option<String> {
    names
        .iter()
        .find_map(|name| headers.get(*name).cloned())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpConfig {
    pub connect_timeout: Duration,
    pub request_timeout: Duration,
    pub retry_times: u32,
    pub request_payer: bool,
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(10),
            request_timeout: Duration::from_secs(30),
            retry_times: 2,
            request_payer: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OssRequest {
    pub method: String,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub body: Option<Vec<u8>>,
}

impl OssRequest {
    pub fn new(method: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            method: method.into(),
            url: url.into(),
            headers: BTreeMap::new(),
            body: None,
        }
    }

    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.insert(name.into(), value.into());
        self
    }

    pub fn with_body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = Some(body.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OssResponse {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorMeta {
    #[serde(rename = "requestId")]
    pub request_id: Option<String>,
    #[serde(rename = "ecCode")]
    pub ec_code: Option<String>,
    #[serde(rename = "hostId")]
    pub host_id: Option<String>,
    #[serde(rename = "statusCode")]
    pub status_code: Option<u16>,
}

#[derive(Clone)]
pub struct HttpClient {
    client: reqwest::Client,
    config: HttpConfig,
}

impl HttpClient {
    pub fn new(config: HttpConfig) -> Result<Self, AppError> {
        let client = reqwest::Client::builder()
            .pool_max_idle_per_host(32)
            // 关闭自动解压：保留 content-encoding 等原始响应头，saveContent 才能原样回写
            .gzip(false)
            .connect_timeout(config.connect_timeout)
            .timeout(config.request_timeout)
            .build()
            .map_err(|error| AppError::Internal(format!("http client: {error}")))?;
        Ok(Self { client, config })
    }

    pub fn config(&self) -> &HttpConfig {
        &self.config
    }

    pub async fn send(&self, request: OssRequest) -> Result<OssResponse, AppError> {
        let mut attempt = 0;
        loop {
            match self.send_once(&request).await {
                Ok(response) => {
                    if is_retryable(&request.method, response.status)
                        && attempt < self.config.retry_times
                    {
                        attempt += 1;
                        tokio::time::sleep(backoff(attempt)).await;
                        continue;
                    }
                    return Ok(response);
                }
                Err(error) => {
                    if is_retryable_error(&request.method) && attempt < self.config.retry_times {
                        attempt += 1;
                        tokio::time::sleep(backoff(attempt)).await;
                        continue;
                    }
                    return Err(error);
                }
            }
        }
    }

    async fn send_once(&self, request: &OssRequest) -> Result<OssResponse, AppError> {
        let method = Method::from_bytes(request.method.as_bytes())
            .map_err(|error| AppError::InvalidArg(format!("invalid method: {error}")))?;
        let mut builder = self.client.request(method, &request.url);
        for (name, value) in &request.headers {
            builder = builder.header(name, value);
        }
        if self.config.request_payer
            && !request
                .headers
                .keys()
                .any(|name| name.eq_ignore_ascii_case(REQUEST_PAYER_HEADER))
        {
            builder = builder.header(REQUEST_PAYER_HEADER, "requester");
        }
        if let Some(body) = &request.body {
            // reqwest 对空 Vec 不会自动附带 Content-Length，OSS 会报 411 MissingContentLength；
            // 空 body（如 0 字节 PutObject、InitiateMultipartUpload 空 POST）须显式补 0。
            let has_length = request
                .headers
                .keys()
                .any(|name| name.eq_ignore_ascii_case("content-length"));
            if body.is_empty() && !has_length {
                builder = builder.header("content-length", "0");
            }
            builder = builder.body(body.clone());
        }

        let response = builder.send().await.map_err(map_reqwest_error)?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .map(|(name, value)| {
                (
                    name.as_str().to_ascii_lowercase(),
                    value.to_str().unwrap_or_default().to_string(),
                )
            })
            .collect();
        let body = response.bytes().await.map_err(map_reqwest_error)?.to_vec();
        Ok(OssResponse {
            status,
            headers,
            body,
        })
    }
}

pub fn error_meta(response: &OssResponse) -> ErrorMeta {
    ErrorMeta {
        request_id: first_header(&response.headers, &REQUEST_ID_HEADERS),
        ec_code: first_header(&response.headers, &EC_CODE_HEADERS),
        host_id: first_header(&response.headers, &HOST_ID_HEADERS),
        status_code: Some(response.status),
    }
}

fn xml_tag(body: &[u8], tag: &str) -> Option<String> {
    let text = String::from_utf8_lossy(body);
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = text.find(&open)? + open.len();
    let end = text[start..].find(&close)? + start;
    let value = text[start..end].trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

/// 把 OSS 错误响应体里的 `<Code>/<Message>/<RequestId>/<HostId>` 拼进消息，便于定位。
pub fn oss_error_detail(status: u16, body: &[u8]) -> String {
    let code = xml_tag(body, "Code");
    let message = xml_tag(body, "Message");
    if code.is_none() && message.is_none() {
        return format!("HTTP {status} from OSS");
    }
    let mut out = format!("HTTP {status} {}", code.unwrap_or_default());
    if let Some(message) = message {
        out.push_str(&format!(": {message}"));
    }
    if let Some(request_id) = xml_tag(body, "RequestId") {
        out.push_str(&format!(" (RequestId={request_id})"));
    }
    if let Some(host_id) = xml_tag(body, "HostId") {
        out.push_str(&format!(" (HostId={host_id})"));
    }
    out
}

/// 同 `oss_error_detail`，但响应体为空（典型是 HEAD 403/404）时补响应头里的
/// `x-oss-ec` / `x-oss-request-id` / `x-oss-host-id`，避免只剩一句 "HTTP 403 from OSS"。
pub fn oss_error_detail_response(response: &OssResponse) -> String {
    let mut detail = oss_error_detail(response.status, &response.body);
    if detail == format!("HTTP {} from OSS", response.status) {
        if let Some(ec_code) = first_header(&response.headers, &EC_CODE_HEADERS) {
            detail.push_str(&format!(" (EC={ec_code})"));
        }
        if let Some(request_id) = first_header(&response.headers, &REQUEST_ID_HEADERS) {
            detail.push_str(&format!(" (RequestId={request_id})"));
        }
        if let Some(host_id) = first_header(&response.headers, &HOST_ID_HEADERS) {
            detail.push_str(&format!(" (HostId={host_id})"));
        }
    }
    detail
}

pub fn status_error(response: &OssResponse) -> Option<AppError> {
    let message = oss_error_detail_response(response);
    match response.status {
        200..=299 => None,
        401 | 403 => Some(AppError::NoPermission(message)),
        404 => Some(AppError::NotFound(message)),
        408 | 504 => Some(AppError::Timeout(message)),
        429 | 500..=599 => Some(AppError::Network(message)),
        _ => Some(AppError::Network(message)),
    }
}

pub fn map_reqwest_error(error: reqwest::Error) -> AppError {
    if error.is_timeout() {
        AppError::Timeout(format!("request timeout: {error}"))
    } else if error.is_connect() {
        AppError::Network(format!("connect failed: {error}"))
    } else {
        AppError::Network(format!("request failed: {error}"))
    }
}

fn is_retryable(method: &str, status: u16) -> bool {
    let method = method.to_ascii_uppercase();
    (method == "GET" || method == "HEAD") && (status == 408 || status == 429 || status >= 500)
}

fn is_retryable_error(method: &str) -> bool {
    let method = method.to_ascii_uppercase();
    method == "GET" || method == "HEAD"
}

fn backoff(attempt: u32) -> Duration {
    Duration::from_millis(100 * 2u64.pow(attempt.min(6)))
}
