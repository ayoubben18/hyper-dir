//! Links that leave the app, opened by macOS in the default browser or mail app.

use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::error::{CoreError, CoreErrorKind, CoreResult};

const SCHEMES: [&str; 3] = ["http", "https", "mailto"];

/// Opens `url` in its default app. Only http, https and mailto links open; any other fails
/// as `unsupportedLink`, since the URL comes from a file's text.
#[tauri::command]
pub fn external_open(app: AppHandle, url: String) -> CoreResult<()> {
    if !allowed(&url) {
        return Err(CoreError::new(
            CoreErrorKind::UnsupportedLink,
            format!("{url} is not an http, https or mailto link"),
        ));
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|error| CoreError::new(CoreErrorKind::Io, error.to_string()))
}

fn allowed(url: &str) -> bool {
    url.split_once(':')
        .is_some_and(|(scheme, _)| SCHEMES.contains(&scheme.to_ascii_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_http_https_and_mailto_links_leave_the_app() {
        for url in [
            "https://example.com",
            "HTTP://example.com",
            "mailto:a@example.com",
        ] {
            assert!(allowed(url), "{url}");
        }
        for url in [
            "file:///etc/hosts",
            "javascript:alert(1)",
            "/etc/hosts",
            "docs/x.md",
            "httpx://a",
        ] {
            assert!(!allowed(url), "{url}");
        }
    }
}
