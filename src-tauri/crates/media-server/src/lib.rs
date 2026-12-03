//! 环回静态/对象流服务：端口回退、Range/206、访问令牌与同步端点（RT B0-014/B0-016/B4-402）。

pub mod object_stream;
pub mod range;
pub mod server;
pub mod sync_endpoint;
pub mod token;
