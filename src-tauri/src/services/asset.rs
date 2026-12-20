use image::imageops::FilterType;
use image::ImageFormat;
use rand::RngCore;
use std::collections::HashSet;
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::time::Duration;

use crate::db::DbManager;
use crate::error::AppResult;
use crate::models::{AssetStorageStats, OrphanAssetInfo, VacuumResult};

const MAX_DOWNLOAD_BYTES: usize = 5 * 1024 * 1024;

pub struct AssetService {
    pub assets_dir: PathBuf,
    client: reqwest::Client,
}

impl AssetService {
    pub fn new(app_data_dir: &PathBuf) -> Self {
        let assets_dir = app_data_dir.join("assets");
        let _ = fs::create_dir_all(&assets_dir);
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { assets_dir, client }
    }

    fn generate_filename(prefix: &str, ext: &str) -> String {
        let mut bytes = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut bytes);
        format!("{}_{}{}", prefix, hex::encode(bytes), ext)
    }

    pub async fn download_image(
        &self,
        url: &str,
        prefix: &str,
        source_url: Option<&str>,
    ) -> Option<String> {
        let mut req = self.client.get(url).header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 BookmarkManager/1.0",
        );
        if let Some(referer) = source_url {
            req = req.header("Referer", referer);
        }

        let resp = req.send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        if let Some(len) = resp.content_length() {
            if len as usize > MAX_DOWNLOAD_BYTES {
                return None;
            }
        }
        let bytes = resp.bytes().await.ok()?;
        if bytes.len() > MAX_DOWNLOAD_BYTES || bytes.is_empty() {
            return None;
        }

        let img = image::load_from_memory(&bytes).ok()?;
        let resized = if img.width() > 1200 || img.height() > 1200 {
            img.resize(1200, 1200, FilterType::Lanczos3)
        } else {
            img
        };

        let mut webp_buf = Cursor::new(Vec::new());
        resized.write_to(&mut webp_buf, ImageFormat::WebP).ok()?;

        let filename = Self::generate_filename(prefix, ".bdi");
        let full_path = self.assets_dir.join(&filename);
        fs::write(&full_path, webp_buf.into_inner()).ok()?;
        Some(filename)
    }

    pub fn save_buffer_as_webp(&self, bytes: &[u8], prefix: &str) -> Option<String> {
        let img = image::load_from_memory(bytes).ok()?;
        let resized = if img.width() > 1200 || img.height() > 1200 {
            img.resize(1200, 1200, FilterType::Lanczos3)
        } else {
            img
        };
        let mut webp_buf = Cursor::new(Vec::new());
        resized.write_to(&mut webp_buf, ImageFormat::WebP).ok()?;
        let filename = Self::generate_filename(prefix, ".bdi");
        let full_path = self.assets_dir.join(&filename);
        fs::write(&full_path, webp_buf.into_inner()).ok()?;
        Some(filename)
    }

    pub fn generate_thumbnail(&self, source_filename: &str) -> Option<String> {
        let src_path = self.assets_dir.join(source_filename);
        let bytes = fs::read(&src_path).ok()?;
        let img = image::load_from_memory(&bytes).ok()?;
        let thumb = img.resize_to_fill(400, 260, FilterType::Lanczos3);

        let mut webp_buf = Cursor::new(Vec::new());
        thumb.write_to(&mut webp_buf, ImageFormat::WebP).ok()?;

        let filename = Self::generate_filename("thumb", ".bdi");
        let dest_path = self.assets_dir.join(&filename);
        fs::write(&dest_path, webp_buf.into_inner()).ok()?;
        Some(filename)
    }

    pub fn delete_asset_if_unreferenced(&self, db_manager: &DbManager, filename: &str) {
        if filename.is_empty() || filename == "pending" {
            return;
        }
        let is_referenced = db_manager
            .with_db(|conn| {
                let bm_count: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM bookmarks WHERE thumbnail_path = ?1 OR preview_path = ?1",
                    [filename],
                    |r| r.get(0),
                )?;
                let dom_count: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM domains WHERE favicon_path = ?1",
                    [filename],
                    |r| r.get(0),
                )?;
                Ok(bm_count + dom_count > 0)
            })
            .unwrap_or(true);

        if !is_referenced {
            let path = self.assets_dir.join(filename);
            if path.exists() {
                let _ = fs::remove_file(path);
            }
        }
    }

    fn get_referenced_filenames(db_manager: &DbManager) -> AppResult<HashSet<String>> {
        db_manager.with_db(|conn| {
            let mut set = HashSet::new();
            let mut stmt = conn.prepare(
                "SELECT thumbnail_path, preview_path FROM bookmarks WHERE thumbnail_path IS NOT NULL OR preview_path IS NOT NULL",
            )?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                let t: Option<String> = row.get(0)?;
                let p: Option<String> = row.get(1)?;
                if let Some(t) = t {
                    if t != "pending" {
                        set.insert(t);
                    }
                }
                if let Some(p) = p {
                    set.insert(p);
                }
            }
            let mut stmt2 =
                conn.prepare("SELECT favicon_path FROM domains WHERE favicon_path IS NOT NULL")?;
            let mut rows2 = stmt2.query([])?;
            while let Some(row) = rows2.next()? {
                let f: Option<String> = row.get(0)?;
                if let Some(f) = f {
                    set.insert(f);
                }
            }
            Ok(set)
        })
    }

    pub fn get_storage_stats(&self, db_manager: &DbManager) -> AppResult<AssetStorageStats> {
        let referenced = Self::get_referenced_filenames(db_manager)?;
        let mut total_files = 0usize;
        let mut total_size_bytes = 0u64;
        let mut active_files = 0usize;
        let mut active_size_bytes = 0u64;
        let mut orphan_files = 0usize;
        let mut orphan_size_bytes = 0u64;
        let mut orphans = Vec::new();

        if self.assets_dir.exists() {
            for entry in fs::read_dir(&self.assets_dir)? {
                let entry = entry?;
                let meta = entry.metadata()?;
                if !meta.is_file() {
                    continue;
                }
                let filename = entry.file_name().to_string_lossy().to_string();
                let size = meta.len();
                total_files += 1;
                total_size_bytes += size;

                if referenced.contains(&filename) {
                    active_files += 1;
                    active_size_bytes += size;
                } else {
                    orphan_files += 1;
                    orphan_size_bytes += size;
                    let asset_type = if filename.starts_with("thumb_") {
                        "thumbnail"
                    } else if filename.starts_with("prev_") {
                        "preview"
                    } else if filename.starts_with("fav_") {
                        "favicon"
                    } else {
                        "other"
                    }
                    .to_string();
                    let modified_at = meta
                        .modified()
                        .ok()
                        .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339())
                        .unwrap_or_default();
                    orphans.push(OrphanAssetInfo {
                        filename,
                        size_bytes: size,
                        modified_at,
                        asset_type,
                    });
                }
            }
        }

        Ok(AssetStorageStats {
            total_files,
            total_size_bytes,
            active_files,
            active_size_bytes,
            orphan_files,
            orphan_size_bytes,
            orphans,
        })
    }

    pub fn vacuum(&self, db_manager: &DbManager) -> AppResult<VacuumResult> {
        let stats = self.get_storage_stats(db_manager)?;
        let mut deleted_count = 0usize;
        let mut reclaimed_bytes = 0u64;
        let mut errors = Vec::new();

        for orphan in stats.orphans {
            let path = self.assets_dir.join(&orphan.filename);
            match fs::remove_file(&path) {
                Ok(_) => {
                    deleted_count += 1;
                    reclaimed_bytes += orphan.size_bytes;
                }
                Err(e) => errors.push(format!("Failed to delete {}: {}", orphan.filename, e)),
            }
        }

        Ok(VacuumResult {
            deleted_count,
            reclaimed_bytes,
            errors,
        })
    }
}
