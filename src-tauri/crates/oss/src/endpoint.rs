use std::collections::BTreeMap;

use osb_core::AppError;

use crate::provider::ProviderKind;
use crate::signer_v1::{percent_encode_component, percent_encode_path};

pub const ACCELERATE_HOST: &str = "oss-accelerate.aliyuncs.com";
pub const INTERNAL_SUFFIX: &str = "-internal.aliyuncs.com";
pub const PUBLIC_SUFFIX: &str = ".aliyuncs.com";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointConfig {
    pub endpoint: String,
    pub bucket: Option<String>,
    pub custom_domain: Option<String>,
    pub accelerate: bool,
    pub internal: bool,
    pub path_style: bool,
    pub secure: bool,
    pub provider: ProviderKind,
    pub region: Option<String>,
}

impl EndpointConfig {
    pub fn new(endpoint: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
            bucket: None,
            custom_domain: None,
            accelerate: false,
            internal: false,
            path_style: false,
            secure: true,
            provider: ProviderKind::AliyunOss,
            region: None,
        }
    }

    pub fn with_provider(mut self, provider: ProviderKind) -> Self {
        self.provider = provider;
        self
    }

    pub fn with_region(mut self, region: impl Into<String>) -> Self {
        self.region = Some(region.into());
        self
    }

    pub fn with_bucket(mut self, bucket: impl Into<String>) -> Self {
        self.bucket = Some(bucket.into());
        self
    }

    pub fn with_custom_domain(mut self, domain: impl Into<String>) -> Self {
        self.custom_domain = Some(domain.into());
        self
    }

    pub fn with_path_style(mut self, path_style: bool) -> Self {
        self.path_style = path_style;
        self
    }

    pub fn with_accelerate(mut self, accelerate: bool) -> Self {
        self.accelerate = accelerate;
        self
    }

    pub fn with_internal(mut self, internal: bool) -> Self {
        self.internal = internal;
        self
    }

    pub fn with_secure(mut self, secure: bool) -> Self {
        self.secure = secure;
        self
    }
}

pub fn validate_endpoint(endpoint: &str) -> Result<String, AppError> {
    let trimmed = endpoint.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidArg(
            "endpoint must not be empty".to_string(),
        ));
    }
    if trimmed.contains("://") || trimmed.contains('/') {
        return Err(AppError::InvalidArg(format!(
            "endpoint must be a bare host: {endpoint}"
        )));
    }
    Ok(trimmed.to_string())
}

pub fn host(config: &EndpointConfig) -> String {
    if let Some(domain) = &config.custom_domain {
        return domain.clone();
    }
    let base = if config.accelerate {
        config
            .provider
            .accelerate_host()
            .map(str::to_string)
            .unwrap_or_else(|| config.endpoint.clone())
    } else if config.internal {
        config
            .provider
            .internal_host(&config.endpoint)
            .unwrap_or_else(|| config.endpoint.clone())
    } else {
        config.endpoint.clone()
    };
    match (&config.bucket, config.path_style) {
        (Some(bucket), false) => format!("{bucket}.{base}"),
        _ => base,
    }
}

pub fn build_path(config: &EndpointConfig, key: Option<&str>) -> String {
    let mut path = String::new();
    let bucket_in_path = config.path_style || config.custom_domain.is_some();
    if bucket_in_path {
        if let Some(bucket) = &config.bucket {
            path.push('/');
            path.push_str(bucket);
        }
    }
    if let Some(key) = key {
        let trimmed = key.trim_start_matches('/');
        if !trimmed.is_empty() {
            path.push('/');
            path.push_str(&percent_encode_path(trimmed));
        }
    }
    if path.is_empty() {
        path.push('/');
    }
    path
}

/// OSS V1 签名 CanonicalResource：`/{bucket}/{object}`。
///
/// 注意：对象 key 必须使用**原始值**，不能使用 `build_path` 的百分号编码值。
/// 例如 key `pt=20260227/a.txt`：URL 路径是 `/pt%3D20260227/a.txt`，但签名资源是
/// `/bucket/pt=20260227/a.txt`。否则 `=`、`+` 等字符会触发 SignatureDoesNotMatch。
pub fn canonical_resource(config: &EndpointConfig, key: Option<&str>) -> String {
    let mut resource = String::from("/");
    if let Some(bucket) = &config.bucket {
        resource.push_str(bucket);
        resource.push('/');
    }
    if let Some(key) = key {
        resource.push_str(key.trim_start_matches('/'));
    }
    resource
}

pub fn build_url(
    config: &EndpointConfig,
    key: Option<&str>,
    query: &BTreeMap<String, String>,
) -> String {
    let scheme = if config.secure { "https" } else { "http" };
    let path = build_path(config, key);

    let mut query_string = String::new();
    let mut separator = '?';
    for (name, value) in query {
        query_string.push(separator);
        query_string.push_str(name);
        if !value.is_empty() {
            query_string.push('=');
            query_string.push_str(&percent_encode_component(value));
        }
        separator = '&';
    }

    format!("{scheme}://{}{path}{query_string}", host(config))
}

#[cfg(test)]
mod canonical_resource_tests {
    use super::*;

    #[test]
    fn virtual_host_includes_bucket_in_signature_resource() {
        let cfg = EndpointConfig::new("oss-cn-hangzhou.aliyuncs.com").with_bucket("demo");
        // URL 路径不含 bucket（虚拟主机）且做了百分号编码
        assert_eq!(build_path(&cfg, None), "/");
        assert_eq!(build_path(&cfg, Some("a/b.txt")), "/a/b.txt");
        assert_eq!(
            build_path(&cfg, Some("pt=20260227/a b.txt")),
            "/pt%3D20260227/a%20b.txt"
        );
        // 签名资源含 bucket，但 object key 保持原始值
        assert_eq!(canonical_resource(&cfg, None), "/demo/");
        assert_eq!(canonical_resource(&cfg, Some("a/b.txt")), "/demo/a/b.txt");
        assert_eq!(
            canonical_resource(&cfg, Some("pt=20260227/a b.txt")),
            "/demo/pt=20260227/a b.txt"
        );
    }

    #[test]
    fn path_style_already_has_bucket() {
        let cfg = EndpointConfig::new("oss-cn-hangzhou.aliyuncs.com")
            .with_bucket("demo")
            .with_path_style(true);
        let path = build_path(&cfg, None);
        assert_eq!(path, "/demo");
        assert_eq!(canonical_resource(&cfg, None), "/demo/");
        assert_eq!(canonical_resource(&cfg, Some("a=b.txt")), "/demo/a=b.txt");
    }
}
