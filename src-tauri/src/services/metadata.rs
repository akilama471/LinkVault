use chromiumoxide::browser::{Browser, BrowserConfig};
use futures::StreamExt;
use scraper::{Html, Selector};
use std::time::Duration;
use tokio::sync::Mutex;
use url::Url;

#[derive(Debug, Clone)]
pub struct WebsiteMetadata {
    pub url: String,
    pub title: String,
    pub description: Option<String>,
    pub domain: String,
    pub favicon_url: Option<String>,
    pub preview_image_url: Option<String>,
    pub screenshot_bytes: Option<Vec<u8>>,
}

pub struct MetadataService {
    client: reqwest::Client,
    spa_browser: Mutex<Option<Browser>>,
}

impl MetadataService {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            client,
            spa_browser: Mutex::new(None),
        }
    }

    pub async fn extract_metadata(&self, target_url: &str, spa_fallback_enabled: bool) -> WebsiteMetadata {
        let domain = Url::parse(target_url)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.to_string()))
            .unwrap_or_else(|| "unknown".to_string());

        let default_meta = WebsiteMetadata {
            url: target_url.to_string(),
            title: domain.clone(),
            description: None,
            domain: domain.clone(),
            favicon_url: Some(format!("https://www.google.com/s2/favicons?domain={domain}&sz=64")),
            preview_image_url: None,
            screenshot_bytes: None,
        };

        let static_res = self.extract_static(target_url, &default_meta).await;
        let is_generic = match &static_res {
            None => true,
            Some(m) => {
                let lower = m.title.to_lowercase();
                m.title.is_empty()
                    || m.title == domain
                    || lower == "untitled"
                    || lower.contains("just a moment")
                    || lower.contains("loading...")
                    || lower.contains("enable javascript")
            }
        };
        let needs_spa = is_generic
            || static_res
                .as_ref()
                .map(|m| m.preview_image_url.is_none())
                .unwrap_or(true);

        if spa_fallback_enabled && needs_spa {
            if let Some(spa_meta) = self.extract_with_chromium(target_url, &default_meta).await {
                if let Some(base) = static_res {
                    return WebsiteMetadata {
                        url: target_url.to_string(),
                        title: if spa_meta.title != domain && !spa_meta.title.is_empty() {
                            spa_meta.title
                        } else {
                            base.title
                        },
                        description: spa_meta.description.or(base.description),
                        domain,
                        favicon_url: spa_meta.favicon_url.or(base.favicon_url),
                        preview_image_url: spa_meta.preview_image_url.or(base.preview_image_url),
                        screenshot_bytes: spa_meta.screenshot_bytes,
                    };
                }
                return spa_meta;
            }
        }

        static_res.unwrap_or(default_meta)
    }

    async fn extract_static(&self, target_url: &str, default_meta: &WebsiteMetadata) -> Option<WebsiteMetadata> {
        let resp = self
            .client
            .get(target_url)
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
            )
            .send()
            .await
            .ok()?;

        if !resp.status().is_success() {
            return None;
        }
        let html = resp.text().await.ok()?;
        let doc = Html::parse_document(&html);

        let get_meta = |attr: &str, val: &str| -> Option<String> {
            let sel = Selector::parse(&format!("meta[{attr}=\"{val}\"]")).ok()?;
            doc.select(&sel)
                .next()
                .and_then(|el| el.value().attr("content"))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        };

        let title = get_meta("property", "og:title")
            .or_else(|| get_meta("name", "twitter:title"))
            .or_else(|| {
                let sel = Selector::parse("title").ok()?;
                doc.select(&sel)
                    .next()
                    .map(|el| el.text().collect::<String>().trim().to_string())
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or_else(|| default_meta.domain.clone());

        let description = get_meta("property", "og:description")
            .or_else(|| get_meta("name", "description"));

        let mut preview_image_url = get_meta("property", "og:image")
            .or_else(|| get_meta("name", "twitter:image"));

        let mut favicon_url = ["apple-touch-icon", "icon", "shortcut icon"]
            .iter()
            .find_map(|rel| {
                let sel = Selector::parse(&format!("link[rel=\"{rel}\"]")).ok()?;
                doc.select(&sel)
                    .next()
                    .and_then(|el| el.value().attr("href"))
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
            .or_else(|| default_meta.favicon_url.clone());

        let base = Url::parse(target_url).ok();
        if let Some(ref b) = base {
            if let Some(ref p) = preview_image_url {
                if !p.starts_with("http") {
                    if let Ok(resolved) = b.join(p) {
                        preview_image_url = Some(resolved.to_string());
                    }
                }
            }
            if let Some(ref f) = favicon_url {
                if !f.starts_with("http") {
                    if let Ok(resolved) = b.join(f) {
                        favicon_url = Some(resolved.to_string());
                    }
                }
            }
        }

        Some(WebsiteMetadata {
            url: target_url.to_string(),
            title,
            description,
            domain: default_meta.domain.clone(),
            favicon_url,
            preview_image_url,
            screenshot_bytes: None,
        })
    }

    async fn launch_shared_browser() -> Option<Browser> {
        let mut builder = BrowserConfig::builder()
            .window_size(1280, 800)
            .arg("--headless=new")
            .arg("--disable-gpu")
            .arg("--no-sandbox");

        if let Some(edge_or_chrome) = Self::find_system_chromium() {
            builder = builder.chrome_executable(edge_or_chrome);
        }

        let config = builder.build().ok()?;
        let (browser, mut handler) = Browser::launch(config).await.ok()?;
        tokio::spawn(async move {
            while let Some(h) = handler.next().await {
                if h.is_err() {
                    break;
                }
            }
        });
        Some(browser)
    }

    /// Reuses a shared headless Chrome/Edge browser instance across SPA fallback scrapes.
    async fn extract_with_chromium(&self, target_url: &str, default_meta: &WebsiteMetadata) -> Option<WebsiteMetadata> {
        let mut guard = self.spa_browser.lock().await;
        if guard.is_none() {
            *guard = Self::launch_shared_browser().await;
        }

        let page_res = match guard.as_ref() {
            Some(browser) => browser.new_page(target_url).await,
            None => return None,
        };

        let page = match page_res {
            Ok(p) => p,
            Err(_) => {
                // Browser may have exited; relaunch once
                *guard = Self::launch_shared_browser().await;
                guard.as_ref()?.new_page(target_url).await.ok()?
            }
        };
        drop(guard);

        let result = tokio::time::timeout(Duration::from_secs(14), async {
            tokio::time::sleep(Duration::from_millis(1500)).await;

            let js = r#"(() => {
                const getMeta = (prop) => {
                    const el = document.querySelector(`meta[property="${prop}"], meta[name="${prop}"]`);
                    return el ? el.getAttribute('content') : null;
                };
                const title = getMeta('og:title') || getMeta('twitter:title') || document.title;
                const description = getMeta('og:description') || getMeta('twitter:description') || getMeta('description');
                const previewImageUrl = getMeta('og:image') || getMeta('twitter:image');
                const icon = document.querySelector('link[rel="apple-touch-icon"], link[rel="icon"], link[rel="shortcut icon"]');
                const faviconUrl = icon ? icon.getAttribute('href') : null;
                return { title, description, previewImageUrl, faviconUrl };
            })()"#;

            let eval = page.evaluate(js).await.ok()?;
            let val: serde_json::Value = eval.into_value().ok()?;

            let title = val
                .get("title")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| default_meta.domain.clone());
            let description = val
                .get("description")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let preview_image_url = val
                .get("previewImageUrl")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let favicon_url = val
                .get("faviconUrl")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            let screenshot_bytes = if preview_image_url.is_none() {
                page.screenshot(chromiumoxide::page::ScreenshotParams::default())
                    .await
                    .ok()
            } else {
                None
            };

            Some(WebsiteMetadata {
                url: target_url.to_string(),
                title,
                description,
                domain: default_meta.domain.clone(),
                favicon_url,
                preview_image_url,
                screenshot_bytes,
            })
        })
        .await
        .ok()
        .flatten();

        let _ = page.close().await;
        result
    }

    fn find_system_chromium() -> Option<std::path::PathBuf> {
        let candidates = [
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        ];
        candidates
            .iter()
            .map(std::path::PathBuf::from)
            .find(|p| p.exists())
    }
}
