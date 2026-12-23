use osb_core::AppError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ProviderKind {
    #[default]
    #[serde(rename = "aliyun_oss")]
    AliyunOss,
    #[serde(rename = "tencent_cos")]
    TencentCos,
    #[serde(rename = "aws_s3")]
    AwsS3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ProviderCapabilities {
    pub sts: bool,
    pub request_payer: bool,
    pub transfer_accelerate: bool,
    pub custom_domain: bool,
    pub object_acl: bool,
    pub bucket_acl: bool,
    pub restore: bool,
    pub symlink: bool,
    pub image_process: bool,
    pub private_link: bool,
}

impl ProviderKind {
    pub fn from_id(id: &str) -> Result<Self, AppError> {
        match id
            .trim()
            .to_ascii_lowercase()
            .replace(['-', ' '], "_")
            .as_str()
        {
            "" | "aliyun_oss" | "aliyun" | "oss" | "alibaba" => Ok(Self::AliyunOss),
            "tencent_cos" | "tencent" | "cos" => Ok(Self::TencentCos),
            "aws_s3" | "aws" | "s3" | "amazon" | "amazon_s3" => Ok(Self::AwsS3),
            other => Err(AppError::InvalidArg(format!(
                "unsupported provider: {other}"
            ))),
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::AliyunOss => "aliyun_oss",
            Self::TencentCos => "tencent_cos",
            Self::AwsS3 => "aws_s3",
        }
    }

    pub fn is_aliyun(self) -> bool {
        matches!(self, Self::AliyunOss)
    }

    pub fn default_region(self) -> &'static str {
        match self {
            Self::AliyunOss => "oss-cn-hangzhou",
            Self::TencentCos => "ap-guangzhou",
            Self::AwsS3 => "us-east-1",
        }
    }

    pub fn region_endpoint(self, region: &str) -> String {
        let trimmed = region.trim().trim_matches('/');
        match self {
            Self::AliyunOss => {
                if trimmed.starts_with("oss-") {
                    format!("{trimmed}.aliyuncs.com")
                } else {
                    format!("oss-{trimmed}.aliyuncs.com")
                }
            }
            Self::TencentCos => format!("cos.{trimmed}.myqcloud.com"),
            Self::AwsS3 => format!("s3.{trimmed}.amazonaws.com"),
        }
    }

    pub fn control_endpoint(self, region: &str) -> String {
        self.region_endpoint(region)
    }

    pub fn accelerate_host(self) -> Option<&'static str> {
        match self {
            Self::AliyunOss => Some("oss-accelerate.aliyuncs.com"),
            Self::TencentCos => None,
            Self::AwsS3 => Some("s3-accelerate.amazonaws.com"),
        }
    }

    pub fn internal_host(self, endpoint: &str) -> Option<String> {
        match self {
            Self::AliyunOss => endpoint
                .strip_suffix(".aliyuncs.com")
                .map(|base| format!("{base}-internal.aliyuncs.com")),
            _ => None,
        }
    }

    pub fn meta_prefix(self) -> &'static str {
        match self {
            Self::AliyunOss => "x-oss-meta-",
            Self::TencentCos => "x-cos-meta-",
            Self::AwsS3 => "x-amz-meta-",
        }
    }

    pub fn security_token_header(self) -> &'static str {
        match self {
            Self::AliyunOss => "x-oss-security-token",
            Self::TencentCos => "x-cos-security-token",
            Self::AwsS3 => "x-amz-security-token",
        }
    }

    pub fn date_header(self) -> &'static str {
        match self {
            Self::AliyunOss => "x-oss-date",
            Self::TencentCos => "x-cos-date",
            Self::AwsS3 => "x-amz-date",
        }
    }

    pub fn request_payer_header(self) -> Option<&'static str> {
        match self {
            Self::AliyunOss => Some("x-oss-request-payer"),
            Self::TencentCos => None,
            Self::AwsS3 => Some("x-amz-request-payer"),
        }
    }

    pub fn request_id_header(self) -> &'static str {
        match self {
            Self::AliyunOss => "x-oss-request-id",
            Self::TencentCos => "x-cos-request-id",
            Self::AwsS3 => "x-amz-request-id",
        }
    }

    pub fn ec_code_header(self) -> Option<&'static str> {
        match self {
            Self::AliyunOss => Some("x-oss-ec"),
            _ => None,
        }
    }

    pub fn host_id_header(self) -> Option<&'static str> {
        match self {
            Self::AliyunOss => Some("x-oss-host-id"),
            _ => None,
        }
    }

    pub fn acl_header(self) -> Option<&'static str> {
        match self {
            Self::AliyunOss => Some("x-oss-acl"),
            Self::TencentCos => Some("x-cos-acl"),
            Self::AwsS3 => Some("x-amz-acl"),
        }
    }

    /// PutObject 条件写（If-Match）请求头名。
    /// 阿里云 OSS 使用 `x-oss-if-match`，标准 `If-Match` 会被忽略导致条件写失效；
    /// 腾讯云 COS 与 AWS S3 使用标准 `If-Match`。值统一为带引号的 ETag。
    pub fn if_match_header(self) -> &'static str {
        match self {
            Self::AliyunOss => "x-oss-if-match",
            Self::TencentCos | Self::AwsS3 => "if-match",
        }
    }

    pub fn copy_source_header(self) -> Option<&'static str> {
        match self {
            Self::AliyunOss => Some("x-oss-copy-source"),
            Self::TencentCos => Some("x-cos-copy-source"),
            Self::AwsS3 => Some("x-amz-copy-source"),
        }
    }

    pub fn storage_class_header(self) -> Option<&'static str> {
        match self {
            Self::AliyunOss => Some("x-oss-storage-class"),
            Self::TencentCos => Some("x-cos-storage-class"),
            Self::AwsS3 => Some("x-amz-storage-class"),
        }
    }

    pub fn restore_header(self) -> Option<&'static str> {
        match self {
            Self::AliyunOss => Some("x-oss-restore"),
            Self::TencentCos => Some("x-cos-restore"),
            Self::AwsS3 => Some("x-amz-restore"),
        }
    }

    pub fn restrict_header(self) -> Option<&'static str> {
        match self {
            Self::AliyunOss => Some("x-oss-restore"),
            Self::TencentCos => Some("x-cos-restore"),
            Self::AwsS3 => Some("x-amz-restore"),
        }
    }

    pub fn bucket_region_header(self) -> Option<&'static str> {
        match self {
            Self::AliyunOss => None,
            Self::TencentCos => Some("x-cos-bucket-region"),
            Self::AwsS3 => Some("x-amz-bucket-region"),
        }
    }

    pub fn error_body_is_xml(self) -> bool {
        true
    }

    pub fn supports_archive_class(self, storage_class: &str) -> bool {
        matches!(
            storage_class.trim().to_ascii_uppercase().as_str(),
            "ARCHIVE" | "GLACIER" | "DEEP_ARCHIVE" | "GLACIER_IR"
        )
    }

    pub fn unify_storage_class(self, storage_class: &str) -> &'static str {
        let upper = storage_class.trim().to_ascii_uppercase();
        match upper.as_str() {
            "STANDARD" | "MAZ_STANDARD" | "INTELLIGENT_TIERING" => "STANDARD",
            "STANDARD_IA" | "ONEZONE_IA" | "IA" | "MAZ_STANDARD_IA" => "IA",
            "ARCHIVE" | "GLACIER" | "DEEP_ARCHIVE" | "GLACIER_IR" => "ARCHIVE",
            _ => "STANDARD",
        }
    }

    pub fn capabilities(self) -> ProviderCapabilities {
        match self {
            Self::AliyunOss => ProviderCapabilities {
                sts: true,
                request_payer: true,
                transfer_accelerate: true,
                custom_domain: true,
                object_acl: true,
                bucket_acl: true,
                restore: true,
                symlink: true,
                image_process: true,
                private_link: true,
            },
            Self::TencentCos => ProviderCapabilities {
                sts: true,
                request_payer: false,
                transfer_accelerate: false,
                custom_domain: false,
                object_acl: true,
                bucket_acl: true,
                restore: true,
                symlink: false,
                image_process: false,
                private_link: false,
            },
            Self::AwsS3 => ProviderCapabilities {
                sts: true,
                request_payer: true,
                transfer_accelerate: true,
                custom_domain: true,
                object_acl: true,
                bucket_acl: true,
                restore: true,
                symlink: false,
                image_process: false,
                private_link: false,
            },
        }
    }

    /// 从 Endpoint host 反推区域（用于签名与桶区域校正）。
    pub fn region_from_endpoint(self, endpoint: &str) -> Option<String> {
        let host = endpoint
            .trim()
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .to_ascii_lowercase();
        match self {
            Self::AliyunOss => host
                .strip_suffix(".aliyuncs.com")
                .map(|value| value.trim_start_matches("oss-").to_string()),
            Self::TencentCos => host
                .strip_prefix("cos.")
                .and_then(|value| value.strip_suffix(".myqcloud.com"))
                .map(str::to_string),
            Self::AwsS3 => {
                if host == "s3-accelerate.amazonaws.com" {
                    return None;
                }
                let base = host.strip_prefix("s3.").unwrap_or(&host);
                base.strip_suffix(".amazonaws.com").map(str::to_string)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_ids_round_trip() {
        for provider in [
            ProviderKind::AliyunOss,
            ProviderKind::TencentCos,
            ProviderKind::AwsS3,
        ] {
            assert_eq!(ProviderKind::from_id(provider.id()).unwrap(), provider);
        }
        assert_eq!(ProviderKind::default(), ProviderKind::AliyunOss);
        assert_eq!(
            ProviderKind::from_id("unknown").unwrap_err().code(),
            "INVALID_ARG"
        );
    }

    #[test]
    fn region_endpoint_rules() {
        assert_eq!(
            ProviderKind::AliyunOss.region_endpoint("cn-hangzhou"),
            "oss-cn-hangzhou.aliyuncs.com"
        );
        assert_eq!(
            ProviderKind::TencentCos.region_endpoint("ap-guangzhou"),
            "cos.ap-guangzhou.myqcloud.com"
        );
        assert_eq!(
            ProviderKind::AwsS3.region_endpoint("us-east-1"),
            "s3.us-east-1.amazonaws.com"
        );
    }
}
