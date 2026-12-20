use rusqlite::params;
use scraper::{Html, Selector};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;
use url::Url;

use crate::commands::bookmarks::row_to_bookmark;
use crate::error::AppResult;
use crate::models::{Bookmark, ExportFilterOptions, HtmlImportResult};
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct BookmarkExportItem {
    id: i64,
    url: String,
    title: Option<String>,
    description: Option<String>,
    notes: Option<String>,
    domain: Option<String>,
    collections: Vec<String>,
    tags: Vec<String>,
    is_favorite: bool,
    is_important: bool,
    created_at: String,
    updated_at: String,
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn csv_escape(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

#[tauri::command]
pub async fn exchange_export(
    app: AppHandle,
    state: State<'_, AppState>,
    options: ExportFilterOptions,
) -> AppResult<serde_json::Value> {
    state.password.check_auth(&state.db)?;

    let (default_name, filter_name, exts): (&str, &str, &[&str]) = match options.format.as_str() {
        "json" => ("LinkVault_Bookmarks.json", "JSON Document", &["json"]),
        "csv" => ("LinkVault_Bookmarks.csv", "CSV Spreadsheet", &["csv"]),
        _ => ("LinkVault_Bookmarks.html", "Netscape HTML Bookmarks", &["html", "htm"]),
    };

    let picked = app
        .dialog()
        .file()
        .set_title("Export Bookmarks")
        .set_file_name(default_name)
        .add_filter(filter_name, exts)
        .blocking_save_file();

    let Some(file_path) = picked else {
        return Ok(serde_json::json!({ "success": false, "canceled": true }));
    };

    let include_trash = options.include_recycle_bin.unwrap_or(false);
    let items: Vec<BookmarkExportItem> = state.db.with_db(|conn| {
        let sql = if options.scope == "collection" {
            if include_trash {
                "SELECT b.* FROM bookmarks b JOIN bookmark_collections bc ON b.id = bc.bookmark_id WHERE bc.collection_id = ?1 ORDER BY b.id ASC"
            } else {
                "SELECT b.* FROM bookmarks b JOIN bookmark_collections bc ON b.id = bc.bookmark_id WHERE bc.collection_id = ?1 AND b.deleted_at IS NULL ORDER BY b.id ASC"
            }
        } else if options.scope == "tag" {
            if include_trash {
                "SELECT b.* FROM bookmarks b JOIN bookmark_tags bt ON b.id = bt.bookmark_id WHERE bt.tag_id = ?1 ORDER BY b.id ASC"
            } else {
                "SELECT b.* FROM bookmarks b JOIN bookmark_tags bt ON b.id = bt.bookmark_id WHERE bt.tag_id = ?1 AND b.deleted_at IS NULL ORDER BY b.id ASC"
            }
        } else if include_trash {
            "SELECT * FROM bookmarks ORDER BY id ASC"
        } else {
            "SELECT * FROM bookmarks WHERE deleted_at IS NULL ORDER BY id ASC"
        };

        let mut stmt = conn.prepare(sql)?;
        let bookmarks: Vec<Bookmark> = if options.scope == "collection" {
            let cid = options.collection_id.unwrap_or(0);
            stmt.query_map([cid], row_to_bookmark)?
                .collect::<Result<Vec<_>, _>>()?
        } else if options.scope == "tag" {
            let tid = options.tag_id.unwrap_or(0);
            stmt.query_map([tid], row_to_bookmark)?
                .collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], row_to_bookmark)?
                .collect::<Result<Vec<_>, _>>()?
        };

        let mut col_stmt = conn.prepare(
            "SELECT c.name FROM collections c
             JOIN bookmark_collections bc ON c.id = bc.collection_id
             WHERE bc.bookmark_id = ?1 AND (c.deleted_at IS NULL OR ?2 = 1)
             ORDER BY c.name ASC",
        )?;
        let mut tag_stmt = conn.prepare(
            "SELECT t.name FROM tags t
             JOIN bookmark_tags bt ON t.id = bt.tag_id
             WHERE bt.bookmark_id = ?1
             ORDER BY t.name ASC",
        )?;
        let mut dom_stmt = conn.prepare("SELECT domain FROM domains WHERE id = ?1")?;

        let inc_flag: i64 = if include_trash { 1 } else { 0 };
        let mut out = Vec::with_capacity(bookmarks.len());
        for b in bookmarks {
            let domain = b.domain_id.and_then(|did| {
                dom_stmt.query_row([did], |r| r.get::<_, String>(0)).ok()
            });
            let collections = col_stmt
                .query_map(params![b.id, inc_flag], |r| r.get::<_, String>(0))?
                .filter_map(|r| r.ok())
                .collect();
            let tags = tag_stmt
                .query_map([b.id], |r| r.get::<_, String>(0))?
                .filter_map(|r| r.ok())
                .collect();

            out.push(BookmarkExportItem {
                id: b.id,
                url: b.url,
                title: b.title,
                description: b.description,
                notes: b.notes,
                domain,
                collections,
                tags,
                is_favorite: b.is_favorite,
                is_important: b.is_important,
                created_at: b.created_at,
                updated_at: b.updated_at,
            });
        }
        Ok(out)
    })?;

    let total = items.len();
    let content = match options.format.as_str() {
        "json" => serde_json::to_string_pretty(&items)?,
        "csv" => {
            let mut lines = vec![
                "id,url,title,description,notes,domain,collections,tags,is_favorite,is_important,created_at".to_string(),
            ];
            for b in &items {
                lines.push(format!(
                    "{},{},{},{},{},{},{},{},{},{},{}",
                    b.id,
                    csv_escape(&b.url),
                    csv_escape(b.title.as_deref().unwrap_or("")),
                    csv_escape(b.description.as_deref().unwrap_or("")),
                    csv_escape(b.notes.as_deref().unwrap_or("")),
                    csv_escape(b.domain.as_deref().unwrap_or("")),
                    csv_escape(&b.collections.join("; ")),
                    csv_escape(&b.tags.join("; ")),
                    b.is_favorite,
                    b.is_important,
                    csv_escape(&b.created_at)
                ));
            }
            lines.join("\n")
        }
        _ => {
            let mut html = String::from(
                "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
            );
            let mut by_col: BTreeMap<String, Vec<&BookmarkExportItem>> = BTreeMap::new();
            let mut uncategorized: Vec<&BookmarkExportItem> = Vec::new();
            for b in &items {
                if b.collections.is_empty() {
                    uncategorized.push(b);
                } else {
                    for col in &b.collections {
                        by_col.entry(col.clone()).or_default().push(b);
                    }
                }
            }

            let render_bm = |out: &mut String, b: &BookmarkExportItem, indent: &str| {
                let title = b.title.as_deref().unwrap_or(&b.url);
                let tags_attr = if b.tags.is_empty() {
                    String::new()
                } else {
                    format!(" TAGS=\"{}\"", html_escape(&b.tags.join(",")))
                };
                out.push_str(&format!(
                    "{indent}<DT><A HREF=\"{}\"{}>{}</A>\n",
                    html_escape(&b.url),
                    tags_attr,
                    html_escape(title)
                ));
                if b.description.is_some() || b.notes.is_some() {
                    let combined = format!(
                        "{}\n{}",
                        b.description.as_deref().unwrap_or(""),
                        b.notes.as_deref().unwrap_or("")
                    )
                    .trim()
                    .to_string();
                    if !combined.is_empty() {
                        out.push_str(&format!("{indent}<DD>{}\n", html_escape(&combined)));
                    }
                }
            };

            for (col_name, list) in by_col {
                html.push_str(&format!("    <DT><H3>{}</H3>\n    <DL><p>\n", html_escape(&col_name)));
                for b in list {
                    render_bm(&mut html, b, "        ");
                }
                html.push_str("    </DL><p>\n");
            }
            for b in uncategorized {
                render_bm(&mut html, b, "    ");
            }
            html.push_str("</DL><p>\n");
            html
        }
    };

    let dest = file_path
        .into_path()
        .map_err(|e| crate::error::AppError::Message(e.to_string()))?;
    fs::write(&dest, content)?;

    Ok(serde_json::json!({
        "success": true,
        "total": total,
        "filePath": dest.to_string_lossy()
    }))
}

#[tauri::command]
pub async fn exchange_import_html(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<serde_json::Value> {
    state.password.check_auth(&state.db)?;

    let picked = app
        .dialog()
        .file()
        .set_title("Import HTML Bookmarks")
        .add_filter("HTML Bookmarks", &["html", "htm"])
        .blocking_pick_file();

    let Some(file_path) = picked else {
        return Ok(serde_json::json!({ "success": false, "canceled": true }));
    };

    let path = file_path
        .into_path()
        .map_err(|e| crate::error::AppError::Message(e.to_string()))?;
    let html_content = fs::read_to_string(&path)?;
    let doc = Html::parse_document(&html_content);
    let sel = Selector::parse("a").unwrap();

    let mut entries: Vec<(String, String, Vec<String>)> = Vec::new();
    for el in doc.select(&sel) {
        if let Some(href) = el.value().attr("href") {
            if href.starts_with("http://") || href.starts_with("https://") {
                let title = el.text().collect::<String>().trim().to_string();
                let tags: Vec<String> = el
                    .value()
                    .attr("tags")
                    .map(|t| {
                        t.split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect()
                    })
                    .unwrap_or_default();
                entries.push((href.to_string(), title, tags));
            }
        }
    }

    let total = entries.len();
    let mut imported = 0usize;
    let mut duplicates = 0usize;
    let mut created_tags = HashSet::new();

    state.db.with_db(|conn| {
        let tx = conn.unchecked_transaction()?;
        for (url, title, tags) in &entries {
            let exists: bool = tx
                .query_row(
                    "SELECT COUNT(*) FROM bookmarks WHERE url = ?1",
                    [url],
                    |r| r.get::<_, i64>(0),
                )
                .map(|c| c > 0)
                .unwrap_or(false);
            if exists {
                duplicates += 1;
                continue;
            }

            let domain_name = Url::parse(url)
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

            let final_title = if title.is_empty() { &domain_name } else { title };
            tx.execute(
                "INSERT INTO bookmarks (url, title, domain_id, thumbnail_path) VALUES (?1, ?2, ?3, 'pending')",
                params![url, final_title, domain_id],
            )?;
            let bm_id = tx.last_insert_rowid();

            for tag_name in tags {
                let tag_id: i64 = match tx
                    .query_row(
                        "SELECT id FROM tags WHERE LOWER(name) = LOWER(?1)",
                        [tag_name],
                        |r| r.get(0),
                    )
                    .ok()
                {
                    Some(id) => id,
                    None => {
                        tx.execute("INSERT INTO tags (name) VALUES (?1)", [tag_name])?;
                        created_tags.insert(tag_name.to_lowercase());
                        tx.last_insert_rowid()
                    }
                };
                tx.execute(
                    "INSERT OR IGNORE INTO bookmark_tags (bookmark_id, tag_id) VALUES (?1, ?2)",
                    params![bm_id, tag_id],
                )?;
            }
            imported += 1;
        }
        tx.commit()?;
        Ok(())
    })?;

    let _ = app.emit("bookmarks:updated", ());
    let _ = app.emit("tags:updated", ());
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

    let res = HtmlImportResult {
        imported,
        duplicates,
        total,
        collections_created: 0,
        tags_created: created_tags.len(),
    };
    Ok(serde_json::json!({ "success": true, "data": res }))
}

#[tauri::command]
pub fn exchange_get_metadata(state: State<'_, AppState>) -> AppResult<serde_json::Value> {
    state.password.check_auth(&state.db)?;
    state.db.with_db(|conn| {
        let total: i64 = conn.query_row(
            "SELECT COUNT(*) FROM bookmarks WHERE deleted_at IS NULL",
            [],
            |r| r.get(0),
        )?;

        let mut c_stmt = conn.prepare(
            "SELECT id, name FROM collections WHERE deleted_at IS NULL ORDER BY name ASC",
        )?;
        let cols: Vec<serde_json::Value> = c_stmt
            .query_map([], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "name": r.get::<_, String>(1)?
                }))
            })?
            .filter_map(|r| r.ok())
            .collect();

        let mut t_stmt = conn.prepare("SELECT id, name FROM tags ORDER BY name ASC")?;
        let tags: Vec<serde_json::Value> = t_stmt
            .query_map([], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "name": r.get::<_, String>(1)?
                }))
            })?
            .filter_map(|r| r.ok())
            .collect();

        Ok(serde_json::json!({
            "success": true,
            "data": {
                "totalBookmarks": total,
                "collections": cols,
                "tags": tags
            }
        }))
    })
}
