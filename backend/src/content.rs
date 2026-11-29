//! Server-side handling of the page body.
//!
//! A body is either a Tiptap JSON document or a markdown page
//! (`{"type":"markdown","text":...}`).
//!
//! For Tiptap documents the backend does not pretend to understand every node;
//! it only does the two things a server must do for safety and search:
//!   * restrict link/image URLs to safe schemes (`javascript:` never lands in
//!     the database, even if a buggy client sends it), and
//!   * derive plain text for FTS5.
//!
//! Markdown text is deliberately stored exactly as typed. It is source code
//! the user edits, and a note can legitimately contain `<script>` or
//! `javascript:` inside a code block or as an example. Rewriting it on save
//! would corrupt that text. Instead, the only code that turns markdown into
//! HTML, `frontend/src/lib/markdown/render.ts`, escapes all raw HTML and
//! applies the same link/image scheme rules as `safe_link`/`safe_image_src`
//! below. `frontend/tests/render.test.ts` pins that behaviour. Nothing else
//! renders markdown text as HTML; FTS snippets are escaped like any other
//! page.

use serde_json::{json, Value};

const MAX_TEXT: usize = 200_000;

/// Returns the sanitized document and its plain-text projection.
pub fn prepare(mut content: Value) -> Result<(Value, String), String> {
    if content.get("type").and_then(Value::as_str) == Some("markdown") {
        return prepare_markdown(&content);
    }
    if content.get("type").and_then(Value::as_str) != Some("doc") {
        return Err("content must be a Tiptap document object".into());
    }
    let mut text = String::new();
    walk(&mut content, &mut text);
    Ok((content, text))
}

/// Markdown is stored verbatim; see the module docs for where it is sanitised.
fn prepare_markdown(content: &Value) -> Result<(Value, String), String> {
    let Some(markdown) = content.get("text").and_then(Value::as_str) else {
        return Err("markdown content needs a string `text`".into());
    };
    let mut text = String::new();
    push_text(&mut text, markdown);
    Ok((json!({"type": "markdown", "text": markdown}), text))
}

fn walk(node: &mut Value, text: &mut String) {
    match node {
        Value::Object(map) => {
            match map.get("type").and_then(Value::as_str) {
                Some("text") => {
                    if let Some(value) = map.get("text").and_then(Value::as_str) {
                        push_text(text, value);
                    }
                    if let Some(marks) = map.get_mut("marks").and_then(Value::as_array_mut) {
                        sanitize_marks(marks);
                    }
                    if map
                        .get("marks")
                        .and_then(Value::as_array)
                        .is_some_and(Vec::is_empty)
                    {
                        map.remove("marks");
                    }
                }
                Some("image") => sanitize_image(map),
                Some("subpage") => {
                    if let Some(title) = map
                        .get("attrs")
                        .and_then(|attrs| attrs.get("title"))
                        .and_then(Value::as_str)
                    {
                        push_text(text, title);
                    }
                }
                _ => {}
            }
            if let Some(children) = map.get_mut("content").and_then(Value::as_array_mut) {
                for child in children {
                    walk(child, text);
                }
            }
        }
        Value::Array(children) => {
            for child in children {
                walk(child, text);
            }
        }
        _ => {}
    }
}

fn sanitize_marks(marks: &mut Vec<Value>) {
    marks.retain(|mark| {
        if mark.get("type").and_then(Value::as_str) != Some("link") {
            return true;
        }
        mark.get("attrs")
            .and_then(|attrs| attrs.get("href"))
            .and_then(Value::as_str)
            .is_some_and(safe_link)
    });
}

fn sanitize_image(map: &mut serde_json::Map<String, Value>) {
    let Some(attrs) = map.get_mut("attrs").and_then(Value::as_object_mut) else {
        return;
    };
    let src = attrs.get("src").and_then(Value::as_str).unwrap_or_default();
    if !safe_image_src(src) {
        attrs.insert("src".into(), Value::String(String::new()));
    }
}

fn safe_link(href: &str) -> bool {
    let href = href.trim();
    let lower = href.to_ascii_lowercase();
    if lower.starts_with("mailto:") {
        return href.len() > "mailto:".len();
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let rest = &href[href.find("://").map(|i| i + 3).unwrap_or(href.len())..];
        return !rest.is_empty() && !rest.starts_with('/');
    }
    false
}

fn safe_image_src(src: &str) -> bool {
    let lower = src.trim().to_ascii_lowercase();
    lower.starts_with("/api/uploads/")
        || lower.starts_with("http://")
        || lower.starts_with("https://")
}

fn push_text(out: &mut String, value: &str) {
    if out.len() >= MAX_TEXT || value.is_empty() {
        return;
    }
    if !out.is_empty() {
        out.push(' ');
    }
    let room = MAX_TEXT.saturating_sub(out.len());
    if value.len() <= room {
        out.push_str(value);
    } else {
        let mut cut = room;
        while !value.is_char_boundary(cut) {
            cut -= 1;
        }
        out.push_str(&value[..cut]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_text_and_titles() {
        let doc = json!({
            "type": "doc",
            "content": [
                {"type": "heading", "attrs": {"level": 1}, "content": [{"type": "text", "text": "Groceries"}]},
                {"type": "paragraph", "content": [
                    {"type": "text", "text": "Milk"}, {"type": "text", "text": "eggs"}
                ]},
                {"type": "subpage", "attrs": {"pageId": "x", "title": "Recipes"}}
            ]
        });
        let (_, text) = prepare(doc).unwrap();
        assert_eq!(text, "Groceries Milk eggs Recipes");
    }

    #[test]
    fn strips_dangerous_links() {
        let doc = json!({
            "type": "doc",
            "content": [{"type": "paragraph", "content": [
                {"type": "text", "text": "bad", "marks": [{"type": "link", "attrs": {"href": "javascript:alert(1)"}}]},
                {"type": "text", "text": "good", "marks": [{"type": "link", "attrs": {"href": "https://example.com"}}]},
                {"type": "text", "text": "mail", "marks": [{"type": "link", "attrs": {"href": "mailto:a@b.co"}}]}
            ]}]
        });
        let (doc, _) = prepare(doc).unwrap();
        let marks = doc["content"][0]["content"].as_array().unwrap();
        assert!(marks[0].get("marks").is_none());
        assert_eq!(marks[1]["marks"][0]["attrs"]["href"], "https://example.com");
        assert_eq!(marks[2]["marks"][0]["attrs"]["href"], "mailto:a@b.co");
    }

    #[test]
    fn keeps_upload_and_http_images_only() {
        let doc = json!({
            "type": "doc",
            "content": [
                {"type": "image", "attrs": {"src": "/api/uploads/abc"}},
                {"type": "image", "attrs": {"src": "javascript:alert(1)"}},
                {"type": "image", "attrs": {"src": "https://example.com/a.png"}}
            ]
        });
        let (doc, _) = prepare(doc).unwrap();
        assert_eq!(doc["content"][0]["attrs"]["src"], "/api/uploads/abc");
        assert_eq!(doc["content"][1]["attrs"]["src"], "");
        assert_eq!(
            doc["content"][2]["attrs"]["src"],
            "https://example.com/a.png"
        );
    }

    #[test]
    fn rejects_non_documents() {
        assert!(prepare(json!({"type": "paragraph"})).is_err());
    }

    #[test]
    fn accepts_markdown_and_drops_extra_keys() {
        let (doc, text) =
            prepare(json!({"type": "markdown", "text": "# Hi\n[x](javascript:1)", "extra": 1}))
                .unwrap();
        assert_eq!(
            doc,
            json!({"type": "markdown", "text": "# Hi\n[x](javascript:1)"})
        );
        assert_eq!(text, "# Hi\n[x](javascript:1)");
    }

    #[test]
    fn rejects_markdown_without_string_text() {
        assert!(prepare(json!({"type": "markdown"})).is_err());
        assert!(prepare(json!({"type": "markdown", "text": 5})).is_err());
    }

    #[test]
    fn clips_markdown_text_projection() {
        let long = "a".repeat(MAX_TEXT + 10);
        let (doc, text) = prepare(json!({"type": "markdown", "text": long})).unwrap();
        assert_eq!(text.len(), MAX_TEXT);
        assert_eq!(doc["text"].as_str().unwrap().len(), MAX_TEXT + 10);
    }
}
