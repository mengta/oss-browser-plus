//! 账号生命周期：按账号归属的判定与停任务决策（登出/切号时暂停并停止该账号任务）。

/// 任务所属账号是否与目标账号一致。
pub fn matches_account(task_account: Option<&str>, active_account: &str) -> bool {
    task_account == Some(active_account)
}

/// 登出/切号时，该任务是否需要被停止。
pub fn should_stop(task_account: Option<&str>, logout_account: &str) -> bool {
    matches_account(task_account, logout_account)
}

pub fn filter_account<'a>(
    tasks: impl Iterator<Item = (Option<&'a str>, &'a str)>,
    active: &str,
) -> Vec<&'a str> {
    tasks
        .filter(|(account, _)| matches_account(*account, active))
        .map(|(_, id)| id)
        .collect()
}
