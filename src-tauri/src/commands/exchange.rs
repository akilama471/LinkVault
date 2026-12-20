use rusqlite::params;
use scraper::{ElementRef, Html, Selector};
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

#[derive(Debug, Clone)]
struct ParsedHtmlBookmark {
    url: String,
    title: String,
    tags: Vec<String>,
    collections: Vec<String>,
}

fn parse_netscape_html(html_content: &str) -> Vec<ParsedHtmlBookmark> {
    let doc = Html::parse_document(html_content);
    let mut results = Vec::new();

    fn walk_dl(dl: ElementRef<'_>, folder_stack: &[String], out: &mut Vec<ParsedHtmlBookmark>) {
        let mut pending_folder: Option<String> = None;

        for child in dl.children() {
            let Some(el) = ElementRef::wrap(child) else {
                continue;
            };
            let tag_name = el.value().name();

            if tag_name.eq_ignore_ascii_case("dt") {
                let mut found_h3: Option<String> = None;
                let mut nested_dl: Option<ElementRef<'_>> = None;

                for dt_child in el.children() {
                    let Some(sub) = ElementRef::wrap(dt_child) else {
                        continue;
                    };
                    let sub_name = sub.value().name();
                    if sub_name.eq_ignore_ascii_case("h3") {
                        let name = sub.text().collect::<String>().trim().to_string();
                        if !name.is_empty() {
                            found_h3 = Some(name);
                        }
                    } else if sub_name.eq_ignore_ascii_case("a") {
                        if let Some(href) = sub.value().attr("href") {
                            let href = href.trim();
                            if href.starts_with("http://") || href.starts_with("https://") {
                                let title = sub.text().collect::<String>().trim().to_string();
                                let tags: Vec<String> = sub
                                    .value()
                                    .attr("tags")
                                    .map(|t| {
                                        t.split(',')
                                            .map(|s| s.trim().to_string())
                                            .filter(|s| !s.is_empty())
                                            .collect()
                                    })
                                    .unwrap_or_default();
                                let collections = folder_stack.last().cloned().into_iter().collect();
                                out.push(ParsedHtmlBookmark {
                                    url: href.to_string(),
                                    title,
                                    tags,
                                    collections,
                                });
                            }
                        }
                    } else if sub_name.eq_ignore_ascii_case("dl") {
                        nested_dl = Some(sub);
                    }
                }

                if let Some(folder_name) = found_h3 {
                    if let Some(dl_el) = nested_dl {
                        let mut next_stack = folder_stack.to_vec();
                        next_stack.push(folder_name);
                        walk_dl(dl_el, &next_stack, out);
                        pending_folder = None;
                    } else {
                        pending_folder = Some(folder_name);
                    }
                } else if let Some(dl_el) = nested_dl {
                    walk_dl(dl_el, folder_stack, out);
                }
            } else if tag_name.eq_ignore_ascii_case("dl") {
                if let Some(folder_name) = pending_folder.take() {
                    let mut next_stack = folder_stack.to_vec();
                    next_stack.push(folder_name);
                    walk_dl(el, &next_stack, out);
                } else {
                    walk_dl(el, folder_stack, out);
                }
            }
        }
    }

    if let Ok(dl_sel) = Selector::parse("dl") {
        if let Some(root_dl) = doc.select(&dl_sel).next() {
            walk_dl(root_dl, &[], &mut results);
        }
    }

    if results.is_empty() {
        if let Ok(a_sel) = Selector::parse("a") {
            for el in doc.select(&a_sel) {
                if let Some(href) = el.value().attr("href") {
                    let href = href.trim();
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
                        results.push(ParsedHtmlBookmark {
                            url: href.to_string(),
                            title,
                            tags,
                            collections: Vec::new(),
                        });
                    }
                }
            }
        }
    }

    results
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

    let app_clone = app.clone();
    let default_name_owned = default_name.to_string();
    let filter_name_owned = filter_name.to_string();
    let exts_owned: Vec<String> = exts.iter().map(|s| s.to_string()).collect();
    let picked = tokio::task::spawn_blocking(move || {
        let ext_refs: Vec<&str> = exts_owned.iter().map(|s| s.as_str()).collect();
        app_clone
            .dialog()
            .file()
            .set_title("Export Bookmarks")
            .set_file_name(&default_name_owned)
            .add_filter(&filter_name_owned, &ext_refs)
            .blocking_save_file()
    })
    .await
    .map_err(|e| crate::error::AppError::Message(e.to_string()))?;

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

    let app_clone = app.clone();
    let picked = tokio::task::spawn_blocking(move || {
        app_clone
            .dialog()
            .file()
            .set_title("Import HTML Bookmarks")
            .add_filter("HTML Bookmarks", &["html", "htm"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| crate::error::AppError::Message(e.to_string()))?;

    let Some(file_path) = picked else {
        return Ok(serde_json::json!({ "success": false, "canceled": true }));
    };

    let path = file_path
        .into_path()
        .map_err(|e| crate::error::AppError::Message(e.to_string()))?;
    let html_content = fs::read_to_string(&path)?;
    let entries = parse_netscape_html(&html_content);

    let total = entries.len();
    let mut imported = 0usize;
    let mut duplicates = 0usize;
    let mut created_tags = HashSet::new();
    let mut created_collections = HashSet::new();

    state.db.with_db(|conn| {
        let tx = conn.unchecked_transaction()?;
        for entry in &entries {
            let existing_id: Option<i64> = tx
                .query_row(
                    "SELECT id FROM bookmarks WHERE url = ?1",
                    [&entry.url],
                    |r| r.get(0),
                )
                .ok();

            let bm_id = if let Some(eid) = existing_id {
                duplicates += 1;
                eid
            } else {
                let domain_name = Url::parse(&entry.url)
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

                let final_title = if entry.title.is_empty() {
                    &domain_name
                } else {
                    &entry.title
                };
                tx.execute(
                    "INSERT INTO bookmarks (url, title, domain_id, thumbnail_path) VALUES (?1, ?2, ?3, 'pending')",
                    params![entry.url, final_title, domain_id],
                )?;
                imported += 1;
                tx.last_insert_rowid()
            };

            for col_name in &entry.collections {
                let col_id: i64 = match tx
                    .query_row(
                        "SELECT id FROM collections WHERE LOWER(name) = LOWER(?1) AND deleted_at IS NULL",
                        [col_name],
                        |r| r.get(0),
                    )
                    .ok()
                {
                    Some(id) => id,
                    None => {
                        tx.execute("INSERT INTO collections (name) VALUES (?1)", [col_name])?;
                        created_collections.insert(col_name.to_lowercase());
                        tx.last_insert_rowid()
                    }
                };
                tx.execute(
                    "INSERT OR IGNORE INTO bookmark_collections (bookmark_id, collection_id) VALUES (?1, ?2)",
                    params![bm_id, col_id],
                )?;
            }

            for tag_name in &entry.tags {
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
        }
        tx.commit()?;
        Ok(())
    })?;

    let _ = app.emit("bookmarks:updated", ());
    let _ = app.emit("collections:updated", ());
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
        collections_created: created_collections.len(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_netscape_h3_folders_and_tags() {
        let html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
        <DL><p>
            <DT><H3>Dev Tools</H3>
            <DL><p>
                <DT><A HREF="https://rust-lang.org" TAGS="rust,systems">Rust</A>
            </DL><p>
            <DT><A HREF="https://example.com">Example</A>
        </DL><p>"#;

        let parsed = parse_netscape_html(html);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].url, "https://rust-lang.org");
        assert_eq!(parsed[0].collections, vec!["Dev Tools".to_string()]);
        assert_eq!(parsed[0].tags, vec!["rust".to_string(), "systems".to_string()]);
        assert_eq!(parsed[1].url, "https://example.com");
        assert!(parsed[1].collections.is_empty());
    }
}
