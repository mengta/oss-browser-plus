//! 旧数据迁移：LevelDB 只读解析、迁移计划与执行、账本与事件、进度名迁移（RT B1-113~118）。
pub mod apply;
pub mod block;
pub mod coding;
pub mod events;
pub mod ledger;
pub mod plan;
pub mod progress_migrate;
pub mod sstable;
pub mod wal;

pub use apply::{apply_plan, migrate_value, ApplyOptions, ApplyReport, EnvelopeCodec};
pub use coding::{ScanError, ScanReason};
pub use events::MigrationEvent;
pub use ledger::{Ledger, LedgerRecord, LEDGER_SCHEMA, STATUS_DONE, STATUS_FAILED, STATUS_SKIPPED};
pub use plan::{build_plan, locate_leveldb, LedgerEntry, MigrationPlan, PlanStatus, ITEM_KINDS};
pub use progress_migrate::{
    hashed_name, legacy_name, migrate_progress, MigrateOutcome, MigrateStatus,
};
pub use sstable::{scan_sstable, scan_sstable_bytes, Record};
pub use wal::{merge_records, scan_wal, scan_wal_bytes, WalRecord};
