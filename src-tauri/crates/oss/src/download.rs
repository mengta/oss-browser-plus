use std::collections::BTreeMap;

use osb_core::AppError;

use crate::client::{ensure_success, OssClient};
use crate::http::{status_error, OssResponse};

impl OssClient {
    /// 下载整个对象（无 Range）。
    pub async fn get_object_bytes(&self, bucket: &str, key: &str) -> Result<Vec<u8>, AppError> {
        let client = self.for_bucket(bucket);
        let response = client
            .request("GET", Some(key), &BTreeMap::new(), BTreeMap::new(), None)
            .await?;
        ensure_success(&response)?;
        Ok(response.body)
    }

    /// 下载对象的一个字节区间（含首尾，`Range: bytes=start-end`，期望 206）。
    pub async fn get_object_range(
        &self,
        bucket: &str,
        key: &str,
        start: u64,
        end: u64,
    ) -> Result<Vec<u8>, AppError> {
        if end < start {
            return Err(AppError::InvalidArg(format!(
                "invalid range: start {start} > end {end}"
            )));
        }
        let client = self.for_bucket(bucket);
        let mut headers = BTreeMap::new();
        headers.insert("range".to_string(), format!("bytes={start}-{end}"));
        let response = client
            .request("GET", Some(key), &BTreeMap::new(), headers, None)
            .await?;
        ensure_success(&response)?;
        Ok(response.body)
    }

    /// 读取对象大小（HEAD `content-length`），用于下载分片规划。
    ///
    /// 部分受限账号允许 GetObject 但 HEAD 被拒（403 且响应无 body，看不到错误 Code）。
    /// HEAD 失败时回退 `GET Range: bytes=0-0`：既校验读权限，也能从 `content-range`
    /// 或错误响应体拿到总大小 / 具体 Code、RequestId。
    pub async fn object_length(&self, bucket: &str, key: &str) -> Result<u64, AppError> {
        match self.head_object_detail(bucket, key).await {
            Ok((meta, _)) => Ok(meta.content_length.unwrap_or(0)),
            Err(_) => {
                let client = self.for_bucket(bucket);
                let mut headers = BTreeMap::new();
                headers.insert("range".to_string(), "bytes=0-0".to_string());
                let response = client
                    .request("GET", Some(key), &BTreeMap::new(), headers, None)
                    .await?;
                if response.status == 416 {
                    return Ok(content_range_total(&response).unwrap_or(0));
                }
                if let Some(error) = status_error(&response) {
                    return Err(error);
                }
                Ok(content_range_total(&response)
                    .or_else(|| {
                        response
                            .headers
                            .get("content-length")
                            .and_then(|value| value.parse::<u64>().ok())
                    })
                    .unwrap_or(0))
            }
        }
    }
}

fn content_range_total(response: &OssResponse) -> Option<u64> {
    let value = response.headers.get("content-range")?;
    value.rsplit('/').next()?.trim().parse::<u64>().ok()
}
