use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use url::Url;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserProfile {
    pub id: String,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedBookmark {
    pub title: String,
    pub url: String,
}

fn browser_data_dir(browser: &str) -> Option<PathBuf> {
    let local_app = std::env::var("LOCALAPPDATA").ok();
    let roaming_app = std::env::var("APPDATA").ok();
    match browser.to_lowercase().as_str() {
        "google chrome" | "chrome" => local_app.map(|l| PathBuf::from(l).join(r"Google\Chrome\User Data")),
        "microsoft edge" | "edge" => local_app.map(|l| PathBuf::from(l).join(r"Microsoft\Edge\User Data")),
        "brave" => local_app.map(|l| PathBuf::from(l).join(r"BraveSoftware\Brave-Browser\User Data")),
        "yandex" | "yandex browser" => local_app.map(|l| PathBuf::from(l).join(r"Yandex\YandexBrowser\User Data")),
        "opera" => roaming_app.map(|r| PathBuf::from(r).join(r"Opera Software\Opera Stable")),
        "mozilla firefox" | "firefox" => roaming_app.map(|r| PathBuf::from(r).join(r"Mozilla\Firefox\Profiles")),
        _ => None,
    }
}

#[tauri::command]
pub fn import_get_profiles(
    state: State<'_, AppState>,
    browser: String,
) -> AppResult<Vec<BrowserProfile>> {
    state.password.check_auth(&state.db)?;
    let data_dir = browser_data_dir(&browser).ok_or_else(|| {
        AppError::Message("Browser data not found on this computer. Ensure the browser is installed.".into())
    })?;
    if !data_dir.exists() {
        return Err(AppError::Message(
            "Browser data not found on this computer. Ensure the browser is installed.".into(),
        ));
    }

    let mut profiles = Vec::new();
    let lower = browser.to_lowercase();

    if lower == "firefox" || lower == "mozilla firefox" {
        if let Ok(entries) = fs::read_dir(&data_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() && p.join("places.sqlite").exists() {
                    let dir_name = entry.file_name().to_string_lossy().to_string();
                    let display = dir_name
                        .split_once('.')
                        .map(|(_, rest)| if rest.is_empty() { dir_name.clone() } else { rest.to_string() })
                        .unwrap_or_else(|| dir_name.clone());
                    profiles.push(BrowserProfile {
                        id: dir_name,
                        name: display,
                        path: p.to_string_lossy().to_string(),
                    });
                }
            }
        }
    } else if lower == "opera" {
        if data_dir.join("Bookmarks").exists() {
            profiles.push(BrowserProfile {
                id: "default".to_string(),
                name: "Default Profile".to_string(),
                path: data_dir.to_string_lossy().to_string(),
            });
        }
    } else if let Ok(entries) = fs::read_dir(&data_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() && (p.join("Bookmarks").exists() || p.join("Preferences").exists()) {
                let dir_name = entry.file_name().to_string_lossy().to_string();
                if dir_name == "Default" || dir_name.starts_with("Profile ") || dir_name == "Guest Profile" {
                    let prefs_name = fs::read_to_string(p.join("Preferences"))
                        .ok()
                        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                        .and_then(|v| {
                            v.get("profile")
                                .and_then(|pr| pr.get("name"))
                                .and_then(|n| n.as_str())
                                .map(|s| s.trim().to_string())
                        })
                        .filter(|s| !s.is_empty());

                    let display = prefs_name.unwrap_or_else(|| {
                        if dir_name == "Default" {
                            "Default Profile".to_string()
                        } else {
                            dir_name.clone()
                        }
                    });
                    profiles.push(BrowserProfile {
                        id: dir_name,
                        name: display,
                        path: p.to_string_lossy().to_string(),
                    });
                }
            }
        }
    }

    if profiles.is_empty() {
        return Err(AppError::Message(
            "No profiles with bookmarks found for this browser.".into(),
        ));
    }

    Ok(profiles)
}

fn collect_chromium_nodes(node: &serde_json::Value, out: &mut Vec<ExtractedBookmark>) {
    if let Some(node_type) = node.get("type").and_then(|v| v.as_str()) {
        if node_type == "url" {
            if let Some(url) = node.get("url").and_then(|v| v.as_str()) {
                if url.starts_with("http://") || url.starts_with("https://") {
                    let title = node
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or(url)
                        .to_string();
                    out.push(ExtractedBookmark {
                        title,
                        url: url.to_string(),
                    });
                }
            }
        }
    }
    if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
        for child in children {
            collect_chromium_nodes(child, out);
        }
    }
}

#[tauri::command]
pub fn import_extract(
    state: State<'_, AppState>,
    browser: String,
    profile_path: String,
) -> AppResult<Vec<ExtractedBookmark>> {
    state.password.check_auth(&state.db)?;
    let p = PathBuf::from(&profile_path);
    if !p.exists() {
        return Err(AppError::Message("Profile path not found".into()));
    }
    let mut out = Vec::new();
    let lower = browser.to_lowercase();

    if lower == "firefox" || lower == "mozilla firefox" {
        let places = p.join("places.sqlite");
        if !places.exists() {
            return Err(AppError::Message("places.sqlite not found".into()));
        }
        let tmp = std::env::temp_dir().join(format!("lv_ff_{}.sqlite", rand::random::<u64>()));
        fs::copy(&places, &tmp)?;
        let res = (|| -> AppResult<()> {
            let conn = Connection::open(&tmp)?;
            let mut stmt = conn.prepare(
                "SELECT b.title, p.url FROM moz_bookmarks b JOIN moz_places p ON b.fk = p.id WHERE b.type = 1 AND p.url LIKE 'http%'",
            )?;
            let rows = stmt.query_map([], |r| {
                let t: Option<String> = r.get(0)?;
                let u: String = r.get(1)?;
                Ok((t, u))
            })?;
            for row in rows.flatten() {
                if row.1.starts_with("http://") || row.1.starts_with("https://") {
                    out.push(ExtractedBookmark {
                        title: row.0.unwrap_or_else(|| row.1.clone()),
                        url: row.1,
                    });
                }
            }
            Ok(())
        })();
        let _ = fs::remove_file(tmp);
        res?;
        return Ok(out);
    }

    let bookmarks_file = p.join("Bookmarks");
    if bookmarks_file.exists() {
        let content = fs::read_to_string(bookmarks_file)?;
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
            if let Some(roots) = json.get("roots").and_then(|r| r.as_object()) {
                for (_k, v) in roots {
                    collect_chromium_nodes(v, &mut out);
                }
            }
        }
    }

    Ok(out)
}

#[tauri::command]
pub fn import_execute(
    app: AppHandle,
    state: State<'_, AppState>,
    bookmarks: Vec<ExtractedBookmark>,
) -> AppResult<serde_json::Value> {
    state.password.check_auth(&state.db)?;
    let valid_bookmarks: Vec<&ExtractedBookmark> = bookmarks
        .iter()
        .filter(|b| b.url.starts_with("http://") || b.url.starts_with("https://"))
        .collect();
    let total = valid_bookmarks.len();
    let mut imported = 0usize;
    let mut duplicates = 0usize;

    state.db.with_db(|conn| {
        let tx = conn.unchecked_transaction()?;
        for item in &valid_bookmarks {
            let exists: bool = tx
                .query_row(
                    "SELECT COUNT(*) FROM bookmarks WHERE url = ?1",
                    [&item.url],
                    |r| r.get::<_, i64>(0),
                )
                .map(|c| c > 0)
                .unwrap_or(false);
            if exists {
                duplicates += 1;
                continue;
            }

            let domain_name = Url::parse(&item.url)
                .ok()
                .and_then(|u| u.host_str().map(|h| h.to_string()))
                .unwrap_or_else(|| "unknown".to_string());

            let domain_id: i64 = match tx
                .query_row(
                    "SELECT id FROM domains WHERE domain = ?1",
                    [&domain_name],
                    |r| r.get(0),
                )
                .ok()
            {
                Some(id) => id,
                None => {
                    tx.execute("INSERT INTO domains (domain) VALUES (?1)", [&domain_name])?;
                    tx.last_insert_rowid()
                }
            };

            let title = if item.title.trim().is_empty() {
                &domain_name
            } else {
                item.title.trim()
            };

            tx.execute(
                "INSERT INTO bookmarks (url, title, domain_id, thumbnail_path) VALUES (?1, ?2, ?3, 'pending')",
                params![item.url, title, domain_id],
            )?;
            imported += 1;
        }
        tx.commit()?;
        Ok(())
    })?;

    let _ = app.emit("bookmarks:updated", ());
    let _ = app.emit("domains:updated", ());
    if imported > 0 {
        state.enrichment.start_job(
            app,
            Arc::clone(&state.db),
            Arc::clone(&state.password),
            Arc::clone(&state.assets),
            Arc::clone(&state.metadata),
        );
    }

    Ok(serde_json::json!({
        "imported": imported,
        "duplicates": duplicates,
        "total": total
    }))
}
