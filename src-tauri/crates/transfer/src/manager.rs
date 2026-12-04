//! 传输任务管理器：串联 Registry 状态机、并发调度、上传/下载执行体、断点检查点与进度推送。

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use osb_core::AppError;
use oss::client::OssClient;
use serde_json::Value;

use crate::checkpoint::{DownloadCheckpoint, UploadCheckpoint};
use crate::control::{is_canceled, CancelToken};
use crate::download::{download_file_resume, DownloadOptions};
use crate::scheduler::ConcurrencyLimiter;
use crate::task::{Registry, TaskSnapshot, TaskStatus, TaskType};
use crate::upload::{upload_file_resume, UploadOptions};

pub type ClientFactory = Arc<dyn Fn() -> OssClient + Send + Sync + 'static>;
pub type ProgressSink = Arc<dyn Fn(&TaskSnapshot) + Send + Sync + 'static>;

#[derive(Debug, Clone)]
pub struct ManagerConfig {
    pub max_upload: usize,
    pub max_download: usize,
    pub checkpoint_dir: PathBuf,
}

impl Default for ManagerConfig {
    fn default() -> Self {
        Self {
            max_upload: 3,
            max_download: 1,
            checkpoint_dir: std::env::temp_dir().join("oss-browser-transfer"),
        }
    }
}

#[derive(Clone)]
enum Spec {
    Upload(UploadOptions),
    Download(DownloadOptions),
}

struct TaskControl {
    task_type: TaskType,
    maker: ClientFactory,
    spec: Spec,
    cancel: CancelToken,
    intent: Mutex<Option<TaskStatus>>,
    account: Mutex<Option<String>>,
}

fn lock_or_recover<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub struct TransferManager {
    registry: Arc<Registry>,
    sink: ProgressSink,
    config: ManagerConfig,
    limiter: Mutex<ConcurrencyLimiter>,
    controls: Mutex<HashMap<String, Arc<TaskControl>>>,
    pending: Mutex<Vec<String>>,
}

impl TransferManager {
    pub fn new(config: ManagerConfig, sink: ProgressSink) -> Arc<Self> {
        let limiter = ConcurrencyLimiter::new(config.max_upload, config.max_download);
        Arc::new(Self {
            registry: Arc::new(Registry::new()),
            sink,
            config,
            limiter: Mutex::new(limiter),
            controls: Mutex::new(HashMap::new()),
            pending: Mutex::new(Vec::new()),
        })
    }

    pub fn get_tasks(&self) -> Vec<TaskSnapshot> {
        self.registry.list()
    }

    pub fn set_account(&self, task_id: &str, account: &str) -> Result<(), AppError> {
        let control = self.control(task_id)?;
        *lock_or_recover(&control.account) = Some(account.to_string());
        if let Some((provider, _)) = account.split_once(':') {
            self.registry.set_provider(task_id, provider).ok();
        }
        Ok(())
    }

    /// 登出/切号：暂停并停止该账号下所有任务，返回处理数量。
    pub fn stop_account(&self, account: &str) -> usize {
        let targets: Vec<(String, Arc<TaskControl>)> = self
            .lock_controls()
            .iter()
            .filter(|(_, control)| {
                crate::account_lifecycle::should_stop(
                    lock_or_recover(&control.account).as_deref(),
                    account,
                )
            })
            .map(|(id, control)| (id.clone(), control.clone()))
            .collect();
        let mut stopped = 0;
        for (id, control) in targets {
            *lock_or_recover(&control.intent) = Some(TaskStatus::Canceled);
            control.cancel.cancel();
            self.lock_pending().retain(|pending| pending != &id);
            if self.is_waiting(&id) {
                self.registry.set_status(&id, TaskStatus::Canceled).ok();
                self.emit(&id);
            }
            stopped += 1;
        }
        stopped
    }

    pub fn get_tasks_for_account(&self, account: &str) -> Vec<TaskSnapshot> {
        let ids: Vec<String> = self
            .lock_controls()
            .iter()
            .filter(|(_, control)| {
                crate::account_lifecycle::matches_account(
                    lock_or_recover(&control.account).as_deref(),
                    account,
                )
            })
            .map(|(id, _)| id.clone())
            .collect();
        ids.iter()
            .filter_map(|id| self.registry.snapshot_of(id))
            .collect()
    }

    pub fn error_detail(&self, task_id: &str) -> Result<Value, AppError> {
        let task = self
            .registry
            .get(task_id)
            .ok_or_else(|| AppError::NotFound(format!("task {task_id} not found")))?;
        Ok(serde_json::json!({
            "ecCode": task.ec_code,
            "requestId": task.request_id,
            "message": crate::errors::redact(&task.message),
        }))
    }

    pub fn clear(&self, task_id: &str) -> Result<(), AppError> {
        self.lock_controls().remove(task_id);
        self.lock_pending().retain(|id| id != task_id);
        self.registry.remove(task_id)
    }

    pub fn clear_failed(&self) -> usize {
        let removed = self.registry.clear_failed();
        let live: HashSet<String> = self
            .registry
            .list()
            .iter()
            .map(|task| task.task_id.clone())
            .collect();
        self.lock_controls().retain(|id, _| live.contains(id));
        removed
    }

    pub fn create_upload(
        self: &Arc<Self>,
        maker: ClientFactory,
        opts: UploadOptions,
        from: Value,
        to: Value,
    ) -> String {
        let total = std::fs::metadata(&opts.file_path)
            .map(|meta| meta.len())
            .unwrap_or(0);
        let id = self.registry.create(
            TaskType::Upload,
            Some(from.clone()),
            Some(to.clone()),
            total,
        );
        let control = Arc::new(TaskControl {
            task_type: TaskType::Upload,
            maker,
            spec: Spec::Upload(opts),
            cancel: CancelToken::new(),
            intent: Mutex::new(None),
            account: Mutex::new(None),
        });
        self.lock_controls().insert(id.clone(), control);
        // 创建阶段不立即开跑，先返回 taskId 让前端 pushTask 登记任务；随后若前端未 resume，
        // 延迟兜底自动启动（仅 Waiting 时），避免 started/finished 事件早于登记而丢失导致卡 waiting。
        self.emit(&id);
        let manager = Arc::clone(self);
        let auto_id = id.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            let pending = manager
                .registry
                .get(&auto_id)
                .map(|task| task.status == TaskStatus::Waiting)
                .unwrap_or(false);
            if pending {
                let _ = manager.resume(&auto_id);
            }
        });
        id
    }

    pub fn create_download(
        self: &Arc<Self>,
        maker: ClientFactory,
        opts: DownloadOptions,
        from: Value,
        to: Value,
    ) -> String {
        let total = std::fs::metadata(&opts.save_path)
            .map(|meta| meta.len())
            .unwrap_or(0);
        let id = self.registry.create(
            TaskType::Download,
            Some(from.clone()),
            Some(to.clone()),
            total,
        );
        let control = Arc::new(TaskControl {
            task_type: TaskType::Download,
            maker,
            spec: Spec::Download(opts),
            cancel: CancelToken::new(),
            intent: Mutex::new(None),
            account: Mutex::new(None),
        });
        self.lock_controls().insert(id.clone(), control);
        // 创建阶段不立即开跑，先返回 taskId 让前端 pushTask 登记任务；随后若前端未 resume，
        // 延迟兜底自动启动（仅 Waiting 时），避免 started/finished 事件早于登记而丢失导致卡 waiting。
        self.emit(&id);
        let manager = Arc::clone(self);
        let auto_id = id.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            let pending = manager
                .registry
                .get(&auto_id)
                .map(|task| task.status == TaskStatus::Waiting)
                .unwrap_or(false);
            if pending {
                let _ = manager.resume(&auto_id);
            }
        });
        id
    }

    pub fn pause(&self, task_id: &str) -> Result<(), AppError> {
        let control = self.control(task_id)?;
        *lock_or_recover(&control.intent) = Some(TaskStatus::Paused);
        control.cancel.cancel();
        self.lock_pending().retain(|id| id != task_id);
        if self.is_waiting(task_id) {
            self.registry.set_status(task_id, TaskStatus::Paused).ok();
            self.emit(task_id);
        }
        Ok(())
    }

    pub fn cancel(&self, task_id: &str) -> Result<(), AppError> {
        let control = self.control(task_id)?;
        *lock_or_recover(&control.intent) = Some(TaskStatus::Canceled);
        control.cancel.cancel();
        self.lock_pending().retain(|id| id != task_id);
        if self.is_waiting(task_id) {
            self.registry.set_status(task_id, TaskStatus::Canceled).ok();
            self.emit(task_id);
        }
        Ok(())
    }

    pub fn resume(self: &Arc<Self>, task_id: &str) -> Result<(), AppError> {
        self.requeue(task_id)
    }

    pub fn retry(self: &Arc<Self>, task_id: &str) -> Result<(), AppError> {
        self.requeue(task_id)
    }

    fn requeue(self: &Arc<Self>, task_id: &str) -> Result<(), AppError> {
        if let Some(task) = self.registry.get(task_id) {
            if task.status == TaskStatus::Started {
                return Ok(());
            }
        }
        let old = self.control(task_id)?;
        let fresh = Arc::new(TaskControl {
            task_type: old.task_type,
            maker: old.maker.clone(),
            spec: old.spec.clone(),
            cancel: CancelToken::new(),
            intent: Mutex::new(None),
            account: Mutex::new(lock_or_recover(&old.account).clone()),
        });
        self.lock_controls().insert(task_id.to_string(), fresh);
        self.registry.set_status(task_id, TaskStatus::Waiting).ok();
        {
            let mut pending = self.lock_pending();
            if !pending.iter().any(|id| id == task_id) {
                pending.push(task_id.to_string());
            }
        }
        self.emit(task_id);
        self.pump();
        Ok(())
    }

    fn lock_pending(&self) -> std::sync::MutexGuard<'_, Vec<String>> {
        self.pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn lock_controls(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<TaskControl>>> {
        self.controls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn lock_limiter(&self) -> std::sync::MutexGuard<'_, ConcurrencyLimiter> {
        self.limiter
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn control(&self, task_id: &str) -> Result<Arc<TaskControl>, AppError> {
        self.lock_controls()
            .get(task_id)
            .cloned()
            .ok_or_else(|| AppError::NotFound(format!("task {task_id} not found")))
    }

    fn is_waiting(&self, task_id: &str) -> bool {
        self.registry
            .get(task_id)
            .map(|task| task.status == TaskStatus::Waiting)
            .unwrap_or(false)
    }

    fn emit(&self, task_id: &str) {
        if let Some(snapshot) = self.registry.snapshot_of(task_id) {
            (self.sink)(&snapshot);
        }
    }

    fn checkpoint_path(&self, task_id: &str, task_type: TaskType) -> PathBuf {
        self.config
            .checkpoint_dir
            .join(format!("{task_id}.{}.cp.json", task_type.as_str()))
    }

    fn pump(self: &Arc<Self>) {
        loop {
            let next = { self.lock_pending().first().cloned() };
            let Some(task_id) = next else {
                return;
            };
            let Some(control) = self.lock_controls().get(&task_id).cloned() else {
                self.lock_pending().retain(|id| id != &task_id);
                continue;
            };
            let acquired = { self.lock_limiter().try_acquire(control.task_type) };
            if !acquired {
                return;
            }
            self.lock_pending().retain(|id| id != &task_id);
            let manager = Arc::clone(self);
            tokio::spawn(async move {
                manager.run_task(task_id, control).await;
            });
        }
    }

    async fn run_task(self: Arc<Self>, task_id: String, control: Arc<TaskControl>) {
        self.registry.set_status(&task_id, TaskStatus::Started).ok();
        self.emit(&task_id);

        let cp_path = self.checkpoint_path(&task_id, control.task_type);
        let outcome = match &control.spec {
            Spec::Upload(opts) => {
                let mut checkpoint = UploadCheckpoint::load(&cp_path).unwrap_or_default();
                let client = (control.maker)();
                let registry = Arc::clone(&self.registry);
                let sink = Arc::clone(&self.sink);
                let id = task_id.clone();
                let result = upload_file_resume(
                    &client,
                    opts,
                    &mut checkpoint,
                    &control.cancel,
                    |loaded, total| {
                        registry.update_progress(&id, loaded, total).ok();
                        if let Some(snapshot) = registry.snapshot_of(&id) {
                            (sink)(&snapshot);
                        }
                    },
                )
                .await;
                match &result {
                    Ok(_) => {
                        let _ = std::fs::remove_file(&cp_path);
                    }
                    Err(error) if !is_canceled(error) => {
                        let _ = checkpoint.save(&cp_path);
                    }
                    Err(_) => {}
                }
                result.map(|outcome| outcome.total)
            }
            Spec::Download(opts) => {
                let mut checkpoint = DownloadCheckpoint::load(&cp_path).unwrap_or_default();
                let client = (control.maker)();
                let registry = Arc::clone(&self.registry);
                let sink = Arc::clone(&self.sink);
                let id = task_id.clone();
                let result = download_file_resume(
                    &client,
                    opts,
                    &mut checkpoint,
                    &control.cancel,
                    |loaded, total| {
                        registry.update_progress(&id, loaded, total).ok();
                        if let Some(snapshot) = registry.snapshot_of(&id) {
                            (sink)(&snapshot);
                        }
                    },
                )
                .await;
                match &result {
                    Ok(_) => {
                        let _ = std::fs::remove_file(&cp_path);
                    }
                    Err(error) if !is_canceled(error) => {
                        let _ = checkpoint.save(&cp_path);
                    }
                    Err(_) => {}
                }
                result.map(|outcome| outcome.total)
            }
        };

        match outcome {
            Ok(total) => {
                self.registry.update_progress(&task_id, total, total).ok();
                self.registry
                    .set_status(&task_id, TaskStatus::Finished)
                    .ok();
            }
            Err(error) if is_canceled(&error) => {
                let intent = lock_or_recover(&control.intent).unwrap_or(TaskStatus::Canceled);
                self.registry.set_status(&task_id, intent).ok();
                if intent == TaskStatus::Canceled {
                    let _ = std::fs::remove_file(&cp_path);
                }
            }
            Err(error) => {
                self.registry
                    .set_error(&task_id, error.code(), "", &error.to_string())
                    .ok();
                self.registry.set_status(&task_id, TaskStatus::Failed).ok();
            }
        }
        self.emit(&task_id);
        self.lock_limiter().release(control.task_type);
        self.pump();
    }
}
