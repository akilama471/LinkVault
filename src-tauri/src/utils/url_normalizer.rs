use std::collections::HashSet;
use url::Url;

#[derive(Debug, Clone)]
pub struct NormalizedUrlResult {
    pub raw_url: String,
    pub normalized_url: String,
    pub clean_host: String,
    pub clean_path: String,
    pub removed_tracking_params: Vec<String>,
    pub protocol: String,
    pub had_trailing_slash: bool,
    pub had_www: bool,
}

fn is_tracking_param(key: &str) -> bool {
    let lower = key.to_lowercase();
    if lower.starts_with("utm_") {
        return true;
    }
    let tracking: HashSet<&str> = [
        "fbclid", "gclid", "gclsrc", "dclid", "msclkid", "zanpid", "igshid",
        "mc_cid", "mc_eid", "yclid", "_hsenc", "_hsmi", "mkt_tok", "twclid",
        "ref", "ref_src", "ref_url", "source", "origin", "feature", "si", "spm",
        "aff_id", "affiliate_id", "click_id",
    ]
    .into_iter()
    .collect();
    tracking.contains(lower.as_str())
}

pub fn normalize_url(raw_url: &str) -> NormalizedUrlResult {
    let mut url_str = raw_url.trim().to_string();
    if !url_str.starts_with("http://") && !url_str.starts_with("https://") {
        url_str = format!("https://{url_str}");
    }

    let parsed = match Url::parse(&url_str) {
        Ok(u) => u,
        Err(_) => {
            return NormalizedUrlResult {
                raw_url: raw_url.to_string(),
                normalized_url: raw_url.trim().to_lowercase(),
                clean_host: String::new(),
                clean_path: String::new(),
                removed_tracking_params: Vec::new(),
                protocol: "unknown".to_string(),
                had_trailing_slash: false,
                had_www: false,
            };
        }
    };

    let protocol = format!("{}:", parsed.scheme());
    let mut hostname = parsed.host_str().unwrap_or("").to_lowercase();
    let mut had_www = false;
    if hostname.starts_with("www.") {
        hostname = hostname[4..].to_string();
        had_www = true;
    }

    let port = parsed.port();
    let host_with_port = match (parsed.scheme(), port) {
        ("http", Some(80)) | ("https", Some(443)) | (_, None) => hostname,
        (_, Some(p)) => format!("{hostname}:{p}"),
    };

    let raw_path = if parsed.path().is_empty() {
        "/"
    } else {
        parsed.path()
    };
    let mut pathname = String::with_capacity(raw_path.len());
    let mut prev_slash = false;
    for ch in raw_path.chars() {
        if ch == '/' {
            if !prev_slash {
                pathname.push('/');
            }
            prev_slash = true;
        } else {
            pathname.push(ch);
            prev_slash = false;
        }
    }

    let mut had_trailing_slash = false;
    if pathname.len() > 1 && pathname.ends_with('/') {
        pathname.pop();
        had_trailing_slash = true;
    }

    let mut removed_tracking_params = Vec::new();
    let mut remaining_params: Vec<(String, String)> = Vec::new();
    for (k, v) in parsed.query_pairs() {
        if is_tracking_param(&k) {
            removed_tracking_params.push(k.into_owned());
        } else {
            remaining_params.push((k.into_owned(), v.into_owned()));
        }
    }
    remaining_params.sort_by(|a, b| a.0.cmp(&b.0));

    let query_string = if remaining_params.is_empty() {
        String::new()
    } else {
        let mut ser = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in &remaining_params {
            ser.append_pair(k, v);
        }
        format!("?{}", ser.finish())
    };

    let normalized_url = format!("{host_with_port}{pathname}{query_string}").to_lowercase();

    NormalizedUrlResult {
        raw_url: raw_url.to_string(),
        normalized_url,
        clean_host: host_with_port,
        clean_path: pathname,
        removed_tracking_params,
        protocol,
        had_trailing_slash,
        had_www,
    }
}
