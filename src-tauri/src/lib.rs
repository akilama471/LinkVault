pub mod commands;
pub mod db;
pub mod error;
pub mod models;
pub mod services;
pub mod state;
pub mod utils;

use std::path::Path;
use std::sync::Arc;
use tauri::http::{
    header::{ACCESS_CONTROL_ALLOW_ORIGIN, CONTENT_TYPE},
    Response, StatusCode,
};
use tauri::{Manager, RunEvent};

use state::AppState;

#[tauri::command]
fn ping() -> &'static str {
    "pong"
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .register_asynchronous_uri_scheme_protocol("asset", |ctx, request, responder| {
            let app_handle = ctx.app_handle().clone();
            let uri = request.uri().clone();
            let allowed_origin = request
                .headers()
                .get("origin")
                .and_then(|v| v.to_str().ok())
                .filter(|o| {
                    matches!(
                        *o,
                        "http://tauri.localhost"
                            | "https://tauri.localhost"
                            | "http://localhost:5173"
                    )
                })
                .unwrap_or("http://tauri.localhost")
                .to_string();

            tauri::async_runtime::spawn(async move {
                let state = app_handle.state::<AppState>();

                if state.password.has_password_set(&state.db) && !state.password.is_auth(&state.db) {
                    responder.respond(
                        Response::builder()
                            .status(StatusCode::UNAUTHORIZED)
                            .body(Vec::new())
                            .unwrap_or_default(),
                    );
                    return;
                }

                let raw_name = if let Some(host) = uri.host() {
                    if !host.is_empty() && host != "localhost" && host != "asset.localhost" {
                        host.to_string()
                    } else {
                        uri.path().trim_start_matches('/').to_string()
                    }
                } else {
                    uri.path().trim_start_matches('/').to_string()
                };

                let decoded = url::form_urlencoded::parse(raw_name.as_bytes())
                    .map(|(k, v)| if v.is_empty() { k.into_owned() } else { format!("{k}={v}") })
                    .collect::<String>();
                let candidate = if decoded.is_empty() { raw_name } else { decoded };

                let Some(file_name) = Path::new(&candidate).file_name() else {
                    responder.respond(
                        Response::builder()
                            .status(StatusCode::FORBIDDEN)
                            .body(Vec::new())
                            .unwrap_or_default(),
                    );
                    return;
                };

                let asset_path = state.assets.assets_dir.join(file_name);
                if !asset_path.starts_with(&state.assets.assets_dir) {
                    responder.respond(
                        Response::builder()
                            .status(StatusCode::FORBIDDEN)
                            .body(Vec::new())
                            .unwrap_or_default(),
                    );
                    return;
                }

                let resp = match tokio::fs::read(&asset_path).await {
                    Ok(bytes) => Response::builder()
                        .status(StatusCode::OK)
                        .header(CONTENT_TYPE, "image/webp")
                        .header(ACCESS_CONTROL_ALLOW_ORIGIN, allowed_origin.as_str())
                        .body(bytes)
                        .unwrap_or_default(),
                    Err(_) => Response::builder()
                        .status(StatusCode::NOT_FOUND)
                        .body(Vec::new())
                        .unwrap_or_default(),
                };
                responder.respond(resp);
            });
        })
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
            let state = AppState::new(app_data_dir)
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;

            if state.password.is_auth(&state.db) && state.db.is_database_open() {
                state.enrichment.start_job(
                    app.handle().clone(),
                    Arc::clone(&state.db),
                    Arc::clone(&state.password),
                    Arc::clone(&state.assets),
                    Arc::clone(&state.metadata),
                );
            }

            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ping,
            // Auth
            commands::auth::auth_has_password,
            commands::auth::auth_set_password,
            commands::auth::auth_remove_password,
            commands::auth::auth_verify_password,
            commands::auth::auth_lock,
            // Database
            commands::database::database_get_stats,
            commands::database::database_optimize,
            // Settings
            commands::settings::settings_get_show_hidden_bookmarks,
            commands::settings::settings_set_show_hidden_bookmarks,
            commands::settings::settings_get_spa_fallback,
            commands::settings::settings_set_spa_fallback,
            // Assets
            commands::assets::assets_get_storage_stats,
            commands::assets::assets_vacuum,
            // Bookmarks
            commands::bookmarks::bookmarks_add,
            commands::bookmarks::bookmarks_get_all,
            commands::bookmarks::bookmarks_get_deleted,
            commands::bookmarks::bookmarks_search,
            commands::bookmarks::bookmarks_update,
            commands::bookmarks::bookmarks_refetch,
            commands::bookmarks::bookmarks_delete,
            commands::bookmarks::bookmarks_bulk_delete,
            commands::bookmarks::bookmarks_bulk_update,
            commands::bookmarks::bookmarks_restore,
            commands::bookmarks::bookmarks_permanent_delete,
            commands::bookmarks::bookmarks_empty_trash,
            // Domains
            commands::domains::domains_get_all,
            commands::domains::domains_rename,
            commands::domains::domains_delete,
            commands::domains::domains_refetch,
            // Tags
            commands::tags::tags_get_all,
            commands::tags::tags_create,
            commands::tags::tags_rename,
            commands::tags::tags_delete,
            commands::tags::tags_get_for_bookmark,
            commands::tags::tags_set_for_bookmark,
            commands::tags::tags_bulk_add,
            commands::tags::tags_bulk_remove,
            commands::tags::tags_get_bookmark_ids,
            // Collections
            commands::collections::collections_get_all,
            commands::collections::collections_get_deleted,
            commands::collections::collections_create,
            commands::collections::collections_rename,
            commands::collections::collections_delete,
            commands::collections::collections_restore,
            commands::collections::collections_permanent_delete,
            commands::collections::collections_empty_trash,
            commands::collections::collections_get_for_bookmark,
            commands::collections::collections_set_for_bookmark,
            commands::collections::collections_bulk_add,
            commands::collections::collections_get_bookmark_ids,
            // Jobs
            commands::jobs::jobs_get_enrichment_logs,
            // Auditor
            commands::auditor::auditor_start_health_check,
            commands::auditor::auditor_stop_health_check,
            commands::auditor::auditor_get_progress,
            commands::auditor::auditor_check_bookmark,
            commands::auditor::auditor_get_summary,
            commands::auditor::auditor_get_duplicates,
            commands::auditor::auditor_merge_duplicates,
            // Browser Launcher
            commands::browser_launcher::settings_get_default_browser,
            commands::browser_launcher::settings_set_default_browser,
            commands::browser_launcher::settings_get_browser_statuses,
            commands::browser_launcher::settings_set_custom_browser_path,
            commands::browser_launcher::settings_clear_custom_browser_path,
            commands::browser_launcher::settings_browse_browser_executable,
            commands::browser_launcher::browser_open_url,
            // Browser Import
            commands::browser_import::import_get_profiles,
            commands::browser_import::import_extract,
            commands::browser_import::import_execute,
            // Exchange
            commands::exchange::exchange_export,
            commands::exchange::exchange_import_html,
            commands::exchange::exchange_get_metadata,
            // Backup
            commands::backup::backup_export,
            commands::backup::backup_import,
            commands::backup::backup_wipe_data,
        ])
        .build(tauri::generate_context!())
        .expect("error while building LinkVault Tauri application");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<AppState>() {
                state.enrichment.stop();
                let _ = state.password.shutdown(&state.db);
            }
        }
    });
}
