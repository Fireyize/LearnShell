//! The `visual` protocol: the blank page an agent's HTML visual runs in (`src/components/HtmlVisual.tsx`).
//! The screen sends the visual's whole document as a message and the page writes it in. It's
//! served here instead of as a `srcdoc` frame because a `srcdoc` frame takes on the app's own
//! security policy, which blocks inline scripts; this page brings its own, which lets them run
//! and blocks everything else: no network, no other pages, no fonts or images but inline ones.

use tauri::http::{Response, header};

pub const SCHEME: &str = "visual";

/// Matches `FRAME_CSP` in `src/lib/visuals.ts`, which the written document repeats.
const CSP: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; font-src data:";

const PAGE: &str = r#"<!doctype html><meta charset="utf-8"><script>
addEventListener("message", (event) => {
  if (event.source !== parent || typeof event.data !== "string") return;
  document.open();
  document.write(event.data);
  document.close();
});
</script>"#;

/// The page, for every request on the protocol.
pub fn page() -> Response<Vec<u8>> {
    Response::builder()
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::CONTENT_SECURITY_POLICY, CSP)
        .body(PAGE.as_bytes().to_vec())
        .expect("a fixed response is valid")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_blocks_everything_but_inline_code() {
        let page = page();
        let csp = page.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(csp.starts_with("default-src 'none';"));
        assert!(csp.contains("script-src 'unsafe-inline'"));
        assert!(!csp.contains("http") && !csp.contains("'self'") && !csp.contains('*'));
        assert!(String::from_utf8_lossy(page.body()).contains("event.source !== parent"));
    }
}
