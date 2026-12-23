#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use tauri::{Emitter, Manager};

fn static_root(handle: &tauri::AppHandle) -> PathBuf {
    let mut base: Option<PathBuf> = None;
    if let Ok(resources) = handle.path().resource_dir() {
        let candidate = resources.join("dist");
        if candidate.exists() {
            base = Some(candidate);
        }
    }
    if base.is_none() {
        if let Ok(cwd) = std::env::current_dir() {
            let candidate = cwd.join("dist");
            if candidate.exists() {
                base = Some(candidate);
            }
        }
    }
    match base {
        Some(dir) => {
            let static_dir = dir.join("static");
            if static_dir.is_dir() {
                static_dir
            } else {
                dir
            }
        }
        None => PathBuf::from("dist/static"),
    }
}

fn spawn_static_server(
    handle: tauri::AppHandle,
    credential: app::commands::credentials::CredentialRuntime,
    sync_token: String,
) {
    tauri::async_runtime::spawn(async move {
        match media_server::server::bind_with_fallback(&media_server::server::PORT_CANDIDATES).await
        {
            Ok(bound) => {
                let port = bound.port;
                let token = media_server::token::PathToken::generate();
                handle
                    .state::<app::commands::system::MediaRuntime>()
                    .mark_ready_with_token(port, token.clone());
                tracing::info!(port, "static server is ready");
                let state = media_server::server::StaticState {
                    root: static_root(&handle),
                    token,
                };
                let sync = media_server::sync_endpoint::SyncState::new(sync_token).with_handler(
                    std::sync::Arc::new(app::commands::credentials::CredentialSyncHandler::new(
                        credential,
                    )),
                );
                if let Err(error) = media_server::server::serve_with_sync(bound, state, sync).await
                {
                    tracing::error!(error = %error, "static server stopped");
                }
            }
            Err(failures) => {
                let errors: Vec<String> = failures
                    .iter()
                    .map(|failure| format!("{}: {}", failure.port, failure.message))
                    .collect();
                handle
                    .state::<app::commands::system::MediaRuntime>()
                    .mark_failed(errors);
                tracing::error!("static server is unavailable on ports 7123-7126");
            }
        }
    });
}

fn main() {
    let level = logging::parse_level(
        &std::env::var("OSS_BROWSER_LOG").unwrap_or_else(|_| "info".to_string()),
    );
    let log_path =
        PathBuf::from(app::bootstrap_inject::default_config_path(None)).join("logs/app.log");
    let _ = logging::init(level, &log_path);
    tracing::info!(
        event = logging::EVENT_APP_START,
        version = env!("CARGO_PKG_VERSION"),
        "oss-browser-plus starting"
    );

    let snapshot = app::bootstrap_inject::BootstrapSnapshot::new(
        app::branding::APP_ID,
        env!("CARGO_PKG_VERSION"),
        app::branding::APP_TITLE,
        app::bootstrap_inject::default_config_path(None),
        cfg!(debug_assertions),
    );
    let script = snapshot.build_script();
    let sync_token = media_server::sync_endpoint::generate_token();
    let sync_script = format!(
        "window.__OSS_SYNC__ = {};",
        serde_json::json!({ "token": sync_token, "ports": [7123, 7124, 7125, 7126] })
    );
    let page_script = script.clone();
    let page_sync_script = sync_script.clone();

    let builder = tauri::Builder::default();
    // E2E 需多实例并存：残留实例会触发单实例锁，导致新实例退出、CDP 连不上
    let builder = if std::env::var_os("OSS_BROWSER_E2E").is_some() {
        builder
    } else {
        builder.plugin(app::lifecycle::plugin())
    };
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .on_page_load(move |webview, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Started) {
                let _ = webview.eval(page_script.clone());
                let _ = webview.eval(page_sync_script.clone());
            }
        })
        .invoke_handler(tauri::generate_handler![
            app::commands::window::system_minimize_window,
            app::commands::window::system_toggle_maximize_window,
            app::commands::window::system_close_window,
            app::commands::window::system_is_window_maximized,
            app::commands::system::system_get_static_server_port,
            app::commands::system::system_get_static_url,
            app::commands::system::system_open_dev_tools,
            app::commands::system::system_refresh_page,
            app::commands::system::system_open_external,
            app::commands::system::system_show_open_dialog,
            app::commands::system::system_show_item_in_folder,
            app::commands::system::system_clipboard_read_text,
            app::commands::system::system_clipboard_write_text,
            app::commands::system::system_read_release_notes,
            app::commands::system::system_report_error,
            app::commands::system::system_detect_internal_endpoint,
            app::commands::oss::oss_list_all_buckets,
            app::commands::oss::oss_list_files,
            app::commands::oss::oss_get_meta,
            app::commands::oss::oss_get_file_info,
            app::commands::oss::oss_create_folder,
            app::commands::oss::oss_get_bucket_acl,
            app::commands::oss::oss_update_bucket_acl,
            app::commands::oss::oss_get_acl,
            app::commands::oss::oss_update_acl,
            app::commands::oss::oss_delete_files,
            app::commands::oss::oss_copy_files,
            app::commands::oss::oss_move_file,
            app::commands::oss::oss_delete_multi_files,
            app::commands::oss::oss_delete_folder,
            app::commands::oss::oss_stop_copy_files,
            app::commands::oss::oss_stop_delete_files,
            app::commands::oss::oss_check_file_exists,
            app::commands::oss::oss_check_folder_exists,
            app::commands::credentials::credentials_is_available,
            app::commands::credentials::credentials_is_available_async,
            app::commands::credentials::credentials_protect,
            app::commands::credentials::credentials_release,
            app::commands::credentials::credentials_aes_gcm_encrypt,
            app::commands::credentials::credentials_aes_gcm_decrypt,
            app::commands::credentials::credentials_legacy_cipher,
            app::commands::credentials::credentials_legacy_decipher,
            app::commands::credentials::credentials_dek_state,
            app::commands::storage::storage_read_progress,
            app::commands::storage::storage_write_progress,
            app::commands::storage::storage_list_progress,
            app::commands::storage::storage_rename_progress,
            app::commands::storage::storage_read_favorites,
            app::commands::storage::storage_write_favorites,
            app::commands::sts::sts_assume_role,
            app::commands::oss::oss_get_content,
            app::commands::oss::oss_save_content,
            app::commands::oss::oss_save_object_as,
            app::commands::oss::oss_get_image_base64_url,
            app::commands::oss::oss_list_all_uploads,
            app::commands::oss::oss_abort_all_uploads,
            app::commands::oss::oss_signature_url,
            app::commands::oss::oss_signature_url2,
            app::commands::oss::oss_list_all_files,
            app::commands::oss::oss_load_object_symlink_meta,
            app::commands::oss::oss_put_object_symlink_meta,
            app::commands::oss::oss_load_storage_status,
            app::commands::oss::oss_list_all_custom_domains,
            app::commands::oss::oss_list_usable_accelarate_domains,
            app::commands::oss::oss_restore_file,
            app::commands::transfer::transfer_create_upload,
            app::commands::transfer::transfer_pause,
            app::commands::transfer::transfer_resume,
            app::commands::transfer::transfer_cancel,
            app::commands::transfer::transfer_clear,
            app::commands::transfer::transfer_create_download,
            app::commands::transfer::transfer_get_tasks,
            app::commands::transfer::transfer_subscribe,
            app::commands::transfer::transfer_unsubscribe,
            app::commands::transfer::transfer_retry,
            app::commands::transfer::transfer_clear_failed,
            app::commands::transfer::transfer_error_detail,
            app::commands::transfer::transfer_scan_folder,
            app::commands::transfer::transfer_ensure_dirs
        ])
        .setup(move |handle| {
            if let Some(window) = handle.get_webview_window("main") {
                window.set_title(app::branding::APP_TITLE)?;
            }
            app::menu::install(handle.handle())?;
            handle.manage(logging::Logger::new(level));
            handle.manage(app::commands::system::MediaRuntime::default());
            handle.manage(bridge::system::SelectedPathRegistry::new());
            handle.manage(app::commands::oss::BatchControl::default());
            let app_data = app::paths::app_data_dir(handle.handle());
            let _ = std::fs::create_dir_all(&app_data);
            app::paths::migrate_legacy_app_data(&app_data);
            if let Some(legacy_root) = storage::legacy_data_dir() {
                if legacy_root != app_data {
                    let _ = storage::migrate_legacy_files(&legacy_root, &app_data);
                }
            }
            let credential =
                app::commands::credentials::CredentialRuntime::new(&app_data.join("enc-dek"));
            handle.manage(credential.clone());
            handle.manage(app::commands::storage::StorageRuntime::new(
                app_data.clone(),
            ));
            let emit_handle = handle.handle().clone();
            let transfer_sink: transfer::manager::ProgressSink =
                std::sync::Arc::new(move |snapshot: &transfer::task::TaskSnapshot| {
                    let _ = emit_handle.emit("transfer:progress", snapshot);
                });
            handle.manage(transfer::manager::TransferManager::new(
                transfer::manager::ManagerConfig {
                    max_upload: 10,
                    max_download: 10,
                    checkpoint_dir: app_data.join("transfer"),
                },
                transfer_sink,
            ));
            let migration_credential = credential.clone();
            spawn_static_server(handle.handle().clone(), credential, sync_token);
            let migration_handle = handle.handle().clone();
            tauri::async_runtime::spawn(async move {
                app::commands::migration::run(migration_handle, migration_credential);
            });
            tracing::info!(
                event = logging::EVENT_WINDOW_CREATED,
                "main window is ready"
            );
            Ok(())
        })
        .run(tauri::generate_context!("../tauri.conf.json"))
        .expect("failed to run oss-browser-plus");
}
