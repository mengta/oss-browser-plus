//! STS AssumeRole 与 RAM 读写方法（RT B1-123 / B4-406~408）。
pub mod ram_errors;
pub mod ram_read;
pub mod ram_write;
pub mod signer;
pub mod sts;

pub use signer::{
    canonicalized_query, percent_encode, sign_params, signature, string_to_sign, SIGNATURE_METHOD,
    SIGNATURE_VERSION,
};
pub use sts::{
    assume_role, endpoint_url, iso8601, iso8601_now, signature_nonce, AssumeRoleRequest,
    StsCredentials, StsError, API_VERSION, DEFAULT_DURATION_SECONDS, DEFAULT_ENDPOINT,
    MAX_DURATION_SECONDS, MIN_DURATION_SECONDS,
};
