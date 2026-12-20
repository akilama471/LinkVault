use std::fs::{self, File};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::error::{AppError, AppResult};
use crate::state::AppState;

#[tauri::command]
pub async fn backup_export(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<serde_json::Value> {
    state.password.check_auth(&state.db)?;

    let app_clone = app.clone();
    let picked = tokio::task::spawn_blocking(move || {
        app_clone
            .dialog()
            .file()
            .set_title("Export Backup")
            .set_file_name("bookmark_manager_backup.zip")
            .add_filter("ZIP Archives", &["zip"])
            .blocking_save_file()
    })
    .await
    .map_err(|e| AppError::Message(e.to_string()))?;

    let Some(file_path) = picked else {
        return Ok(serde_json::json!({ "success": false, "canceled": true }));
    };

    let dest = file_path
        .into_path()
        .map_err(|e| AppError::Message(e.to_string()))?;

    let _ = state.db.checkpoint_wal();

    let file = File::create(&dest)?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    if state.db.db_path.exists() {
        zip.start_file("bookmark_manager.sqlite", options)?;
        let mut db_file = File::open(&state.db.db_path)?;
        std::io::copy(&mut db_file, &mut zip)?;
    }

    let vault_meta_path = state.app_data_dir.join("vault.meta.json");
    if vault_meta_path.exists() {
        zip.start_file("vault.meta.json", options)?;
        let mut meta_file = File::open(&vault_meta_path)?;
        std::io::copy(&mut meta_file, &mut zip)?;
    }

    if state.assets.assets_dir.exists() {
        for entry in fs::read_dir(&state.assets.assets_dir)? {
            let entry = entry?;
            if entry.metadata()?.is_file() {
                let name = entry.file_name().to_string_lossy().to_string();
                zip.start_file(format!("assets/{name}"), options)?;
                let mut f = File::open(entry.path())?;
                std::io::copy(&mut f, &mut zip)?;
            }
        }
    }

    zip.finish()?;
    Ok(serde_json::json!({ "success": true }))
}

#[tauri::command]
pub async fn backup_import(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<serde_json::Value> {
    state.password.check_auth(&state.db)?;

    let app_clone = app.clone();
    let picked = tokio::task::spawn_blocking(move || {
        app_clone
            .dialog()
            .file()
            .set_title("Import Backup")
            .add_filter("ZIP Archives", &["zip"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| AppError::Message(e.to_string()))?;

    let Some(file_path) = picked else {
        return Ok(serde_json::json!({ "success": false, "canceled": true }));
    };

    let app_clone2 = app.clone();
    let confirmed = tokio::task::spawn_blocking(move || {
        app_clone2
            .dialog()
            .message("Importing a backup will overwrite all current bookmarks, collections, and settings. The application will restart automatically. Are you sure you want to proceed?")
            .title("Overwrite Data?")
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancel)
            .blocking_show()
    })
    .await
    .map_err(|e| AppError::Message(e.to_string()))?;

    if !confirmed {
        return Ok(serde_json::json!({ "success": false, "canceled": true }));
    }

    let zip_path = file_path
        .into_path()
        .map_err(|e| AppError::Message(e.to_string()))?;

    state.enrichment.stop();
    state.db.close();

    let file = File::open(&zip_path)?;
    let mut archive = ZipArchive::new(file)?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(enclosed) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        if entry.is_dir() {
            continue;
        }
        let target = if enclosed == std::path::Path::new("bookmark_manager.sqlite") {
            state.db.db_path.clone()
        } else if enclosed == std::path::Path::new("vault.meta.json") {
            state.app_data_dir.join("vault.meta.json")
        } else if enclosed.starts_with("assets") {
            let fname = enclosed.file_name().unwrap_or_default();
            state.assets.assets_dir.join(fname)
        } else {
            continue;
        };

        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = File::create(&target)?;
        std::io::copy(&mut entry, &mut out)?;
    }

    state.db.open_database()?;
    let _ = app.emit("bookmarks:updated", ());
    let _ = app.emit("collections:updated", ());
    let _ = app.emit("tags:updated", ());
    let _ = app.emit("domains:updated", ());

    Ok(serde_json::json!({ "success": true }))
}

#[tauri::command]
pub async fn backup_wipe_data(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<serde_json::Value> {
    state.password.check_auth(&state.db)?;

    let app_clone = app.clone();
    let confirmed = tokio::task::spawn_blocking(move || {
        app_clone
            .dialog()
            .message("This will permanently delete all bookmarks, tags, collections, domains, and cached images. This action cannot be undone. Are you sure you want to wipe all data?")
            .title("Wipe All Data?")
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancel)
            .blocking_show()
    })
    .await
    .map_err(|e| AppError::Message(e.to_string()))?;

    if !confirmed {
        return Ok(serde_json::json!({ "success": false, "canceled": true }));
    }

    state.enrichment.stop();
    state.db.with_db(|conn| {
        conn.execute_batch(
            "DELETE FROM bookmark_tags;
             DELETE FROM bookmark_collections;
             DELETE FROM bookmarks;
             DELETE FROM tags;
             DELETE FROM collections;
             DELETE FROM domains;",
        )?;
        Ok(())
    })?;

    if state.assets.assets_dir.exists() {
        for entry in fs::read_dir(&state.assets.assets_dir)? {
            let entry = entry?;
            if entry.metadata()?.is_file() {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    let _ = app.emit("bookmarks:updated", ());
    let _ = app.emit("collections:updated", ());
    let _ = app.emit("tags:updated", ());
    let _ = app.emit("domains:updated", ());

    Ok(serde_json::json!({ "success": true }))
}
