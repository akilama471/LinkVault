use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use url::Url;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserStatusInfo {
    pub name: String,
    pub detected: bool,
    pub path: Option<String>,
    pub is_custom: bool,
}

const SPECIFIC_BROWSERS: &[&str] = &[
    "Google Chrome",
    "Mozilla Firefox",
    "Microsoft Edge",
    "Opera",
    "Yandex",
    "Brave",
];

fn default_candidates(browser: &str) -> Vec<PathBuf> {
    let local_app = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let prog_files = std::env::var("PROGRAMFILES").unwrap_or_else(|_| r"C:\Program Files".into());
    let prog_files_x86 =
        std::env::var("PROGRAMFILES(X86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());

    match browser {
        "Google Chrome" => vec![
            PathBuf::from(&prog_files).join(r"Google\Chrome\Application\chrome.exe"),
            PathBuf::from(&prog_files_x86).join(r"Google\Chrome\Application\chrome.exe"),
            PathBuf::from(&local_app).join(r"Google\Chrome\Application\chrome.exe"),
        ],
        "Microsoft Edge" => vec![
            PathBuf::from(&prog_files_x86).join(r"Microsoft\Edge\Application\msedge.exe"),
            PathBuf::from(&prog_files).join(r"Microsoft\Edge\Application\msedge.exe"),
        ],
        "Mozilla Firefox" => vec![
            PathBuf::from(&prog_files).join(r"Mozilla Firefox\firefox.exe"),
            PathBuf::from(&prog_files_x86).join(r"Mozilla Firefox\firefox.exe"),
        ],
        "Brave" => vec![
            PathBuf::from(&prog_files).join(r"BraveSoftware\Brave-Browser\Application\brave.exe"),
            PathBuf::from(&local_app).join(r"BraveSoftware\Brave-Browser\Application\brave.exe"),
        ],
        "Opera" => vec![
            PathBuf::from(&local_app).join(r"Programs\Opera\opera.exe"),
            PathBuf::from(&prog_files).join(r"Opera\opera.exe"),
        ],
        "Yandex" => vec![
            PathBuf::from(&local_app).join(r"Yandex\YandexBrowser\Application\browser.exe"),
        ],
        _ => Vec::new(),
    }
}

fn setting_key_for_browser(browser: &str) -> String {
    format!(
        "browser_path_{}",
        browser.to_lowercase().replace(' ', "_")
    )
}

fn get_custom_path(state: &AppState, browser: &str) -> Option<String> {
    let key = setting_key_for_browser(browser);
    state
        .db
        .with_db(|conn| {
            let val: Option<String> = conn
                .query_row(
                    "SELECT value FROM application_settings WHERE key = ?1",
                    [&key],
                    |r| r.get(0),
                )
                .ok();
            Ok(val)
        })
        .ok()
        .flatten()
        .filter(|s| !s.is_empty())
}

fn resolve_browser_path(state: &AppState, browser: &str) -> (Option<String>, bool) {
    if let Some(custom) = get_custom_path(state, browser) {
        if PathBuf::from(&custom).exists() {
            return (Some(custom), true);
        }
    }
    for cand in default_candidates(browser) {
        if cand.exists() {
            return (Some(cand.to_string_lossy().to_string()), false);
        }
    }
    (None, false)
}

#[tauri::command]
pub fn settings_get_default_browser(state: State<'_, AppState>) -> AppResult<String> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let val: Option<String> = conn
            .query_row(
                "SELECT value FROM application_settings WHERE key = 'default_browser'",
                [],
                |r| r.get(0),
            )
            .ok();
        Ok(val.unwrap_or_else(|| "Default Browser".to_string()))
    })
}

#[tauri::command]
pub fn settings_set_default_browser(
    state: State<'_, AppState>,
    browser: String,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        conn.execute(
            "INSERT INTO application_settings (key, value) VALUES ('default_browser', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [&browser],
        )?;
        Ok(())
    })?;
    Ok(true)
}

#[tauri::command]
pub fn settings_get_browser_statuses(
    state: State<'_, AppState>,
) -> AppResult<HashMap<String, BrowserStatusInfo>> {
    state.password.check_auth(&state.db)?;
    let mut out = HashMap::new();
    for &b in SPECIFIC_BROWSERS {
        let (path, is_custom) = resolve_browser_path(&state, b);
        out.insert(
            b.to_string(),
            BrowserStatusInfo {
                name: b.to_string(),
                detected: path.is_some(),
                path,
                is_custom,
            },
        );
    }

    // Persist validated browser statuses in application_settings
    if let Ok(json) = serde_json::to_string(&out) {
        let _ = state.db.with_db(|conn| {
            conn.execute(
                "INSERT INTO application_settings (key, value) VALUES ('browser_statuses_cache', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [&json],
            )?;
            Ok(())
        });
    }

    Ok(out)
}

#[tauri::command]
pub fn settings_set_custom_browser_path(
    state: State<'_, AppState>,
    browser: String,
    custom_path: String,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    let key = setting_key_for_browser(&browser);
    state.db.with_db(|conn| {
        conn.execute(
            "INSERT INTO application_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            rusqlite::params![key, custom_path],
        )?;
        Ok(())
    })?;
    Ok(true)
}

#[tauri::command]
pub fn settings_clear_custom_browser_path(
    state: State<'_, AppState>,
    browser: String,
) -> AppResult<bool> {
    state.password.check_auth(&state.db)?;
    let key = setting_key_for_browser(&browser);
    state.db.with_db(|conn| {
        conn.execute("DELETE FROM application_settings WHERE key = ?1", [&key])?;
        Ok(())
    })?;
    Ok(true)
}

#[tauri::command]
pub async fn settings_browse_browser_executable(
    app: AppHandle,
    state: State<'_, AppState>,
    browser: String,
) -> AppResult<serde_json::Value> {
    state.password.check_auth(&state.db)?;
    let app_clone = app.clone();
    let browser_title = format!("Select {browser} Executable");
    let picked = tokio::task::spawn_blocking(move || {
        app_clone
            .dialog()
            .file()
            .set_title(&browser_title)
            .add_filter("Executable", &["exe"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| AppError::Message(e.to_string()))?;

    match picked {
        Some(path) => {
            let p_str = path.to_string();
            let key = setting_key_for_browser(&browser);
            state.db.with_db(|conn| {
                conn.execute(
                    "INSERT INTO application_settings (key, value) VALUES (?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    rusqlite::params![key, p_str],
                )?;
                Ok(())
            })?;
            Ok(serde_json::json!({ "success": true, "path": p_str }))
        }
        None => Ok(serde_json::json!({ "success": false, "canceled": true })),
    }
}

fn validate_http_url(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    let parsed = Url::parse(trimmed)
        .map_err(|_| AppError::Message("Invalid URL format".into()))?;
    match parsed.scheme() {
        "http" | "https" => Ok(parsed.to_string()),
        other => Err(AppError::Message(format!(
            "Unsupported URL scheme '{other}': only http:// and https:// are allowed"
        ))),
    }
}

#[tauri::command]
pub fn browser_open_url(
    state: State<'_, AppState>,
    url: String,
    browser_name: Option<String>,
) -> AppResult<serde_json::Value> {
    state.password.check_auth(&state.db)?;
    let safe_url = validate_http_url(&url)?;
    let target_browser = browser_name.unwrap_or_else(|| "Default Browser".to_string());

    if target_browser == "Default Browser" || target_browser == "Always Ask" {
        #[cfg(target_os = "windows")]
        Command::new("cmd")
            .args(["/C", "start", "", &safe_url])
            .spawn()
            .map_err(|e| AppError::Message(format!("Failed to open URL: {e}")))?;
        #[cfg(not(target_os = "windows"))]
        Command::new("xdg-open")
            .arg(&safe_url)
            .spawn()
            .map_err(|e| AppError::Message(format!("Failed to open URL: {e}")))?;
        return Ok(serde_json::json!({ "success": true }));
    }

    let (exe_opt, _) = resolve_browser_path(&state, &target_browser);
    match exe_opt {
        Some(exe) => {
            Command::new(&exe)
                .arg(&safe_url)
                .spawn()
                .map_err(|e| AppError::Message(format!("Failed to launch {target_browser}: {e}")))?;
            Ok(serde_json::json!({ "success": true }))
        }
        None => Ok(serde_json::json!({
            "success": false,
            "notFound": true,
            "browser": target_browser
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::validate_http_url;

    #[test]
    fn validates_http_and_https_only() {
        assert!(validate_http_url("https://example.com/a?b=1").is_ok());
        assert!(validate_http_url("http://localhost:5173").is_ok());
        assert!(validate_http_url("file:///C:/Windows/System32/calc.exe").is_err());
        assert!(validate_http_url("javascript:alert(1)").is_err());
        assert!(validate_http_url("cmd.exe /c calc").is_err());
    }
}
