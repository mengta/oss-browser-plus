//! 本地数据：路径与原子写、进度文件、收藏、设置与 AK 历史（RT B1-108~112）。
pub mod ak_history;
pub mod atomic;
pub mod dek_slot;
pub mod favorites;
pub mod paths;
pub mod progress;
pub mod settings;

pub use ak_history::{AkEntry, AkHistory};
pub use atomic::{assert_basename, atomic_write, atomic_write_string};
pub use dek_slot::FileDekSlot;
pub use favorites::FavoritesStore;
pub use paths::{app_paths, legacy_data_dir, migrate_legacy_files};
pub use progress::ProgressStore;
pub use settings::Settings;
