use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MigrationEvent {
    pub phase: String,
    pub item: String,
    pub done: u64,
    pub total: u64,
    pub message: String,
}
