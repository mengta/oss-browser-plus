//! OSS 客户端：V1 签名、HTTP 传输、列举、对象操作、批量、ACL、分片上传、下载与签名地址。

pub mod acl;
pub mod batch;
pub mod bucket;
pub mod client;
pub mod crc64;
pub mod domains;
pub mod download;
pub mod endpoint;
pub mod http;
pub mod list;
pub mod multipart;
pub mod multipart_upload;
pub mod object;
pub mod preview;
pub mod probe;
pub mod provider;
pub mod restore;
pub mod search;
pub mod sign;
pub mod signer;
pub mod signer_cos;
pub mod signer_s3_v4;
pub mod signer_v1;
pub mod storage_status;
pub mod symlink;
