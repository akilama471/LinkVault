use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use url::Url;

use crate::error::AppResult;
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserProfile {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedBookmark {
    pub title: String,
    pub url: String,
}

fn chromium_user_data_dir(browser: &str) -> Option<PathBuf> {
    let local_app = std::env::var("LOCALAPPDATA").ok()?;
    let rel = match browser {
        "Google Chrome" | "chrome" => r"Google\Chrome\User Data",
        "Microsoft Edge" | "edge" => r"Microsoft\Edge\User Data",
        "Brave" | "brave" => r"BraveSoftware\Brave-Browser\User Data",
        "Opera" | "opera" => r"Opera Software\Opera Stable",
        _ => return None,
    };
    Some(PathBuf::from(local_app).join(rel))
}

#[tauri::command]
pub fn import_get_profiles(
    state: State<'_, AppState>,
    browser: String,
) -> AppResult<Vec<BrowserProfile>> {
    state.password.check_auth(&state.db)?;
    let mut profiles = Vec::new();

    if browser.eq_ignore_ascii_case("firefox") || browser == "Mozilla Firefox" {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let ff_dir = PathBuf::from(appdata).join(r"Mozilla\Firefox\Profiles");
            if let Ok(entries) = fs::read_dir(ff_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_dir() && p.join("places.sqlite").exists() {
                        profiles.push(BrowserProfile {
                            name: entry.file_name().to_string_lossy().to_string(),
                            path: p.to_string_lossy().to_string(),
                        });
                    }
                }
            }
        }
        return Ok(profiles);
    }

    if let Some(base) = chromium_user_data_dir(&browser) {
        if base.join("Bookmarks").exists() {
            profiles.push(BrowserProfile {
                name: "Default".to_string(),
                path: base.to_string_lossy().to_string(),
            });
        }
        if let Ok(entries) = fs::read_dir(&base) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() && p.join("Bookmarks").exists() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name == "Default" || name.starts_with("Profile ") {
                        profiles.push(BrowserProfile {
                            name,
                            path: p.to_string_lossy().to_string(),
                        });
                    }
                }
            }
        }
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
    let mut out = Vec::new();

    if browser.eq_ignore_ascii_case("firefox") || browser == "Mozilla Firefox" {
        let places = p.join("places.sqlite");
        if places.exists() {
            let tmp = std::env::temp_dir().join(format!("lv_ff_{}.sqlite", rand::random::<u64>()));
            let _ = fs::copy(&places, &tmp);
            if let Ok(conn) = Connection::open(&tmp) {
                if let Ok(mut stmt) = conn.prepare(
                    "SELECT b.title, p.url FROM moz_bookmarks b JOIN moz_places p ON b.fk = p.id WHERE b.type = 1",
                ) {
                    if let Ok(rows) = stmt.query_map([], |r| {
                        let t: Option<String> = r.get(0)?;
                        let u: String = r.get(1)?;
                        Ok((t, u))
                    }) {
                        for row in rows.flatten() {
                            if row.1.starts_with("http://") || row.1.starts_with("https://") {
                                out.push(ExtractedBookmark {
                                    title: row.0.unwrap_or_else(|| row.1.clone()),
                                    url: row.1,
                                });
                            }
                        }
                    }
                }
            }
            let _ = fs::remove_file(tmp);
        }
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
    let mut imported = 0usize;
    let mut duplicates = 0usize;

    state.db.with_db(|conn| {
        let tx = conn.unchecked_transaction()?;
        for item in &bookmarks {
            if !item.url.starts_with("http://") && !item.url.starts_with("https://") {
                continue;
            }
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
        "total": bookmarks.len()
    }))
}
