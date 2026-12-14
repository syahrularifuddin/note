use axum::body::Body;
use axum::http::{header, HeaderMap, Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use note_backend::config::Config;
use note_backend::{app, auth, build_state, AppState};
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;

struct TestApp {
    router: Router,
    state: AppState,
    #[allow(dead_code)]
    dir: TempDir,
}

async fn setup() -> TestApp {
    let dir = TempDir::new().unwrap();
    let config = Config {
        database_path: dir.path().join("note.db"),
        uploads_dir: dir.path().join("uploads"),
        port: 0,
        cookie_secure: false,
        session_ttl_secs: 3600,
        google: note_backend::config::GoogleConfig {
            client_id: "test-client".into(),
            client_secret: "test-secret".into(),
        },
    };
    let state = build_state(config).await.unwrap();
    TestApp {
        router: app(state.clone()),
        state,
        dir,
    }
}

async fn send(app: &TestApp, request: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
    let response = app.router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let body = response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    (status, headers, body)
}

async fn json_call(
    app: &TestApp,
    method: Method,
    path: &str,
    cookie: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    let request = match body {
        Some(body) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let (status, _, bytes) = send(app, request).await;
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, value)
}

/// A session for the pre-accounts `owner` user (see migration 0004), who owns
/// the seeded "default" workspace.
async fn login_ok(app: &TestApp) -> String {
    session_for(app, "owner").await
}

async fn session_for(app: &TestApp, user: &str) -> String {
    let cookie = auth::issue_session(&app.state, note_backend::db::now_ms(), user)
        .await
        .unwrap();
    cookie.split(';').next().unwrap().to_string()
}

async fn create_page(app: &TestApp, cookie: &str, parent: Option<&str>, title: &str) -> Value {
    let (status, body) = json_call(
        app,
        Method::POST,
        "/api/pages",
        Some(cookie),
        Some(json!({ "parent_id": parent, "title": title })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "create page: {body}");
    body
}

#[tokio::test]
async fn health_is_open_and_everything_else_needs_a_session() {
    let app = setup().await;

    let (status, _, _) = send(
        &app,
        Request::builder()
            .uri("/health")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    for (method, path) in [
        (Method::GET, "/api/pages"),
        (Method::POST, "/api/pages"),
        (Method::GET, "/api/pages/x"),
        (Method::GET, "/api/trash"),
        (Method::GET, "/api/search?q=hi"),
        (Method::GET, "/api/uploads/x"),
        (Method::GET, "/api/auth/me"),
        (Method::POST, "/api/auth/logout"),
    ] {
        let (status, _) = json_call(&app, method.clone(), path, None, None).await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "{method} {path} must require a session"
        );
    }
}

#[tokio::test]
async fn the_session_cookie_is_hardened_and_logout_clears_it() {
    let app = setup().await;

    // The password login is gone for good.
    let (status, _) = json_call(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({ "password": "anything" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let set_cookie = auth::issue_session(&app.state, note_backend::db::now_ms(), "owner")
        .await
        .unwrap();
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Strict"));
    assert!(set_cookie.contains("Path=/"));
    assert!(!set_cookie.contains("Secure"), "insecure test config");

    let cookie = set_cookie.split(';').next().unwrap().to_string();
    let (status, _) = json_call(&app, Method::GET, "/api/auth/me", Some(&cookie), None).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = json_call(&app, Method::POST, "/api/auth/logout", Some(&cookie), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = json_call(&app, Method::GET, "/api/auth/me", Some(&cookie), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn page_crud_and_version_conflicts() {
    let app = setup().await;
    let cookie = login_ok(&app).await;

    let created = create_page(&app, &cookie, None, "First").await;
    let id = created["id"].as_str().unwrap().to_string();
    assert_eq!(created["version"], 1);

    let (status, patched) = json_call(
        &app,
        Method::PATCH,
        &format!("/api/pages/{id}"),
        Some(&cookie),
        Some(json!({
            "version": 1,
            "title": "First page",
            "content": {
                "type": "doc",
                "content": [{"type": "paragraph", "content": [
                    {"type": "text", "text": "buy milk"}
                ]}]
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{patched}");
    assert_eq!(patched["version"], 2);

    let (status, page) = json_call(
        &app,
        Method::GET,
        &format!("/api/pages/{id}"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["title"], "First page");
    assert_eq!(page["version"], 2);
    assert_eq!(
        page["content"]["content"][0]["content"][0]["text"],
        "buy milk"
    );

    // A second tab still holding version 1 must not overwrite version 2 blindly.
    let (status, conflict) = json_call(
        &app,
        Method::PATCH,
        &format!("/api/pages/{id}"),
        Some(&cookie),
        Some(json!({ "version": 1, "title": "stale" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(conflict["error"], "version_conflict");
    assert_eq!(conflict["current_version"], 2);

    // The UI's "overwrite" path.
    let (status, forced) = json_call(
        &app,
        Method::PATCH,
        &format!("/api/pages/{id}"),
        Some(&cookie),
        Some(json!({ "version": 1, "force": true, "title": "I meant this" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    // Title/icon-only patches do not bump version, so nothing about the open
    // editor's body state becomes stale.
    assert_eq!(forced["version"], 2);
    let (_, page) = json_call(
        &app,
        Method::GET,
        &format!("/api/pages/{id}"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(page["title"], "I meant this");
}

#[tokio::test]
async fn title_only_patches_do_not_bump_the_version() {
    let app = setup().await;
    let cookie = login_ok(&app).await;
    let page = create_page(&app, &cookie, None, "Rename me").await;
    let id = page["id"].as_str().unwrap();

    let (status, result) = json_call(
        &app,
        Method::PATCH,
        &format!("/api/pages/{id}"),
        Some(&cookie),
        Some(json!({ "force": true, "title": "Renamed from the sidebar" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        result["version"], 1,
        "a rename must not invalidate open editors"
    );

    // A body edit still participates in optimistic concurrency.
    let (status, result) = json_call(
        &app,
        Method::PATCH,
        &format!("/api/pages/{id}"),
        Some(&cookie),
        Some(json!({
            "version": 1,
            "content": {"type": "doc", "content": [{"type": "paragraph"}]}
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result["version"], 2);
}

#[tokio::test]
async fn null_icon_clears_it() {
    let app = setup().await;
    let cookie = login_ok(&app).await;
    let page = create_page(&app, &cookie, None, "Iconic").await;
    let id = page["id"].as_str().unwrap();
    let path = format!("/api/pages/{id}");

    let (status, _) = json_call(
        &app,
        Method::PATCH,
        &path,
        Some(&cookie),
        Some(json!({ "force": true, "icon": "🐢" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = json_call(
        &app,
        Method::PATCH,
        &path,
        Some(&cookie),
        Some(json!({ "force": true, "title": "Still iconic" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, page) = json_call(&app, Method::GET, &path, Some(&cookie), None).await;
    assert_eq!(page["icon"], "🐢", "a missing icon keeps it");

    let (status, _) = json_call(
        &app,
        Method::PATCH,
        &path,
        Some(&cookie),
        Some(json!({ "force": true, "icon": null })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, page) = json_call(&app, Method::GET, &path, Some(&cookie), None).await;
    assert_eq!(page["icon"], Value::Null);
}

#[tokio::test]
async fn dangerous_links_never_reach_the_database() {
    let app = setup().await;
    let cookie = login_ok(&app).await;
    let page = create_page(&app, &cookie, None, "Links").await;
    let id = page["id"].as_str().unwrap();

    let (status, _) = json_call(
        &app,
        Method::PATCH,
        &format!("/api/pages/{id}"),
        Some(&cookie),
        Some(json!({
            "version": 1,
            "content": {
                "type": "doc",
                "content": [{"type": "paragraph", "content": [
                    {"type": "text", "text": "x", "marks": [
                        {"type": "link", "attrs": {"href": "javascript:alert(1)"}}
                    ]}
                ]}]
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (_, page) = json_call(
        &app,
        Method::GET,
        &format!("/api/pages/{id}"),
        Some(&cookie),
        None,
    )
    .await;
    assert!(page["content"]["content"][0]["content"][0]["marks"].is_null());
}

#[tokio::test]
async fn tree_search_and_moves() {
    let app = setup().await;
    let cookie = login_ok(&app).await;

    let a = create_page(&app, &cookie, None, "Groceries").await;
    let a_id = a["id"].as_str().unwrap().to_string();
    let b = create_page(&app, &cookie, Some(&a_id), "Milk list").await;
    let b_id = b["id"].as_str().unwrap().to_string();
    let c = create_page(&app, &cookie, Some(&b_id), "Eggs").await;
    let c_id = c["id"].as_str().unwrap().to_string();

    let (_, tree) = json_call(&app, Method::GET, "/api/pages", Some(&cookie), None).await;
    assert_eq!(tree.as_array().unwrap().len(), 3);
    let b_summary = tree
        .as_array()
        .unwrap()
        .iter()
        .find(|page| page["id"] == b_id.as_str())
        .unwrap();
    assert_eq!(b_summary["parent_id"], a_id.as_str());

    // A page cannot be moved inside its own subtree.
    let (status, _) = json_call(
        &app,
        Method::POST,
        &format!("/api/pages/{a_id}/move"),
        Some(&cookie),
        Some(json!({ "parent_id": c_id })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Move C to the root, at the end.
    let (status, moved) = json_call(
        &app,
        Method::POST,
        &format!("/api/pages/{c_id}/move"),
        Some(&cookie),
        Some(json!({ "parent_id": null })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{moved}");
    assert!(moved["parent_id"].is_null());

    // Reorder roots: put C before A.
    let (status, _) = json_call(
        &app,
        Method::POST,
        &format!("/api/pages/{c_id}/move"),
        Some(&cookie),
        Some(json!({ "parent_id": null, "after_id": a_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, tree) = json_call(&app, Method::GET, "/api/pages", Some(&cookie), None).await;
    let roots: Vec<&str> = tree
        .as_array()
        .unwrap()
        .iter()
        .filter(|page| page["parent_id"].is_null())
        .map(|page| page["id"].as_str().unwrap())
        .collect();
    assert_eq!(roots, vec![a_id.as_str(), c_id.as_str()]);

    // Body text is searchable, not just titles.
    json_call(
        &app,
        Method::PATCH,
        &format!("/api/pages/{b_id}"),
        Some(&cookie),
        Some(json!({
            "version": 1,
            "content": {"type": "doc", "content": [
                {"type": "paragraph", "content": [{"type": "text", "text": "buy oat milk"}]}
            ]}
        })),
    )
    .await;
    let (status, hits) =
        json_call(&app, Method::GET, "/api/search?q=milk", Some(&cookie), None).await;
    assert_eq!(status, StatusCode::OK);
    let hits = hits.as_array().unwrap();
    assert!(!hits.is_empty());
    assert!(hits.iter().any(|hit| hit["id"] == b_id.as_str()));

    let (_, hits) = json_call(&app, Method::GET, "/api/search?q=", Some(&cookie), None).await;
    assert!(
        !hits.as_array().unwrap().is_empty(),
        "empty query → recent pages"
    );
}

#[tokio::test]
async fn markdown_pages_store_raw_text_and_are_searchable() {
    let app = setup().await;
    let cookie = login_ok(&app).await;

    let (status, _) = json_call(
        &app,
        Method::POST,
        "/api/pages",
        Some(&cookie),
        Some(json!({ "title": "Bad", "kind": "html" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, created) = json_call(
        &app,
        Method::POST,
        "/api/pages",
        Some(&cookie),
        Some(json!({ "title": "Notes", "kind": "markdown" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    assert_eq!(created["content"], json!({"type": "markdown", "text": ""}));
    let id = created["id"].as_str().unwrap().to_string();
    let doc = create_page(&app, &cookie, None, "Plain").await;

    let (_, tree) = json_call(&app, Method::GET, "/api/pages", Some(&cookie), None).await;
    let kind_of = |id: &str| {
        tree.as_array()
            .unwrap()
            .iter()
            .find(|page| page["id"] == id)
            .unwrap()["kind"]
            .clone()
    };
    assert_eq!(kind_of(&id), "markdown");
    assert_eq!(kind_of(doc["id"].as_str().unwrap()), "doc");

    let (status, patched) = json_call(
        &app,
        Method::PATCH,
        &format!("/api/pages/{id}"),
        Some(&cookie),
        Some(json!({
            "version": 1,
            "content": {"type": "markdown", "text": "# Plan\n\nwater the zucchini"}
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{patched}");
    assert_eq!(patched["version"], 2);

    let (_, page) = json_call(
        &app,
        Method::GET,
        &format!("/api/pages/{id}"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(page["version"], 2);
    assert_eq!(page["content"]["type"], "markdown");
    assert_eq!(page["content"]["text"], "# Plan\n\nwater the zucchini");

    let (status, hits) = json_call(
        &app,
        Method::GET,
        "/api/search?q=zucchini",
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let hits = hits.as_array().unwrap();
    assert!(hits
        .iter()
        .any(|hit| hit["id"] == id.as_str() && hit["kind"] == "markdown"));

    // Duplicating a markdown page creates a doc and patches markdown into it:
    // the stored kind must follow the body.
    let copy = create_page(&app, &cookie, None, "Copy").await;
    let copy_id = copy["id"].as_str().unwrap().to_string();
    let (status, _) = json_call(
        &app,
        Method::PATCH,
        &format!("/api/pages/{copy_id}"),
        Some(&cookie),
        Some(json!({"version": 1, "content": {"type": "markdown", "text": "copied"}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, list) = json_call(&app, Method::GET, "/api/pages", Some(&cookie), None).await;
    let copied = list
        .as_array()
        .unwrap()
        .iter()
        .find(|page| page["id"] == copy_id.as_str())
        .unwrap();
    assert_eq!(copied["kind"], "markdown");

    // A title-only rename must keep the body in the search index.
    let (status, _) = json_call(
        &app,
        Method::PATCH,
        &format!("/api/pages/{id}"),
        Some(&cookie),
        Some(json!({"force": true, "title": "Garden"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, hits) = json_call(
        &app,
        Method::GET,
        "/api/search?q=zucchini",
        Some(&cookie),
        None,
    )
    .await;
    assert!(hits
        .as_array()
        .unwrap()
        .iter()
        .any(|hit| hit["id"] == id.as_str()));
}

#[tokio::test]
async fn trash_moves_subtrees_and_restore_respects_deleted_parents() {
    let app = setup().await;
    let cookie = login_ok(&app).await;

    let a = create_page(&app, &cookie, None, "A").await;
    let a_id = a["id"].as_str().unwrap().to_string();
    let b = create_page(&app, &cookie, Some(&a_id), "B").await;
    let b_id = b["id"].as_str().unwrap().to_string();
    let c = create_page(&app, &cookie, Some(&b_id), "C").await;
    let c_id = c["id"].as_str().unwrap().to_string();

    // Delete B: B and C leave the tree together.
    let (status, _) = json_call(
        &app,
        Method::DELETE,
        &format!("/api/pages/{b_id}"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = json_call(
        &app,
        Method::GET,
        &format!("/api/pages/{c_id}"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (_, trash) = json_call(&app, Method::GET, "/api/trash", Some(&cookie), None).await;
    let trash = trash.as_array().unwrap();
    assert_eq!(trash.len(), 1, "only the deleted subtree root is listed");
    assert_eq!(trash[0]["id"], b_id.as_str());

    // Restore puts B and C back under A.
    let (status, restored) = json_call(
        &app,
        Method::POST,
        &format!("/api/pages/{b_id}/restore"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{restored}");
    assert_eq!(restored["parent_id"], a_id.as_str());
    let (status, _) = json_call(
        &app,
        Method::GET,
        &format!("/api/pages/{c_id}"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Delete B, then delete A in a separate operation.
    json_call(
        &app,
        Method::DELETE,
        &format!("/api/pages/{b_id}"),
        Some(&cookie),
        None,
    )
    .await;
    json_call(
        &app,
        Method::DELETE,
        &format!("/api/pages/{a_id}"),
        Some(&cookie),
        None,
    )
    .await;
    let (_, trash) = json_call(&app, Method::GET, "/api/trash", Some(&cookie), None).await;
    let ids: Vec<&str> = trash
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    assert!(ids.contains(&a_id.as_str()));
    assert!(ids.contains(&b_id.as_str()));

    // B's parent is still deleted, so restoring B makes it a root page.
    let (status, restored) = json_call(
        &app,
        Method::POST,
        &format!("/api/pages/{b_id}/restore"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(restored["parent_id"].is_null());
    let (status, _) = json_call(
        &app,
        Method::GET,
        &format!("/api/pages/{c_id}"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "restoring B brings back C");

    // Delete A forever: its whole subtree is gone.
    let (status, _) = json_call(
        &app,
        Method::DELETE,
        &format!("/api/pages/{a_id}/permanent"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = json_call(
        &app,
        Method::GET,
        &format!("/api/pages/{a_id}"),
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

fn multipart_request(boundary: &str, bytes: &[u8], filename: &str) -> Request<Body> {
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    Request::builder()
        .method(Method::POST)
        .uri("/api/uploads")
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap()
}

#[tokio::test]
async fn uploads_validate_by_content_and_are_only_served_to_sessions() {
    let app = setup().await;
    let cookie = login_ok(&app).await;

    // A real 1x1 transparent PNG.
    let png: &[u8] = &[
        0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, b'I', b'H', b'D',
        b'R', 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f,
        0x15, 0xc4, 0x89,
    ];
    let mut request = multipart_request("boundary123", png, "image.png");
    request
        .headers_mut()
        .insert(header::COOKIE, cookie.parse().unwrap());
    let (status, _headers, body) = send(&app, request).await;
    assert_eq!(status, StatusCode::OK);
    let uploaded: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(uploaded["mime"], "image/png");
    let url = uploaded["url"].as_str().unwrap().to_string();

    // Not authenticated → no image.
    let (status, _, _) = send(
        &app,
        Request::builder().uri(&url).body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let request = Request::builder()
        .uri(&url)
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let (status, headers, bytes) = send(&app, request).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers.get(header::CONTENT_TYPE).unwrap(), "image/png");
    assert_eq!(headers.get("x-content-type-options").unwrap(), "nosniff");
    assert_eq!(bytes, png);

    // Another account cannot fetch it, even with the id.
    let other = google_session(&app, "me@example.com").await;
    let (status, _) = json_call(&app, Method::GET, &url, Some(&other), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // SVG is refused even when the extension says .png.
    let mut request = multipart_request("boundary123", b"<svg onload=\"alert(1)\"/>", "x.png");
    request
        .headers_mut()
        .insert(header::COOKIE, cookie.parse().unwrap());
    let (status, _, _) = send(&app, request).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);

    // Size cap.
    let mut big = png.to_vec();
    big.resize(10 * 1024 * 1024 + 1, 0);
    let mut request = multipart_request("boundary123", &big, "big.png");
    request
        .headers_mut()
        .insert(header::COOKIE, cookie.parse().unwrap());
    let (status, _, _) = send(&app, request).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn cross_origin_writes_are_rejected() {
    let app = setup().await;
    let cookie = login_ok(&app).await;

    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/pages")
        .header(header::HOST, "note.halosyahrul.com")
        .header(header::ORIGIN, "https://evil.example")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({"title": "x"}).to_string()))
        .unwrap();
    let (status, _, _) = send(&app, request).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/pages")
        .header(header::HOST, "note.halosyahrul.com")
        .header(header::ORIGIN, "https://note.halosyahrul.com")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({"title": "from the app"}).to_string()))
        .unwrap();
    let (status, _, _) = send(&app, request).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn workspaces_keep_their_page_trees_apart() {
    let app = setup().await;
    let cookie = login_ok(&app).await;
    let c = Some(cookie.as_str());

    let (_, list) = json_call(&app, Method::GET, "/api/workspaces", c, None).await;
    assert_eq!(list[0]["id"], "default");

    let (status, work) = json_call(
        &app,
        Method::POST,
        "/api/workspaces",
        c,
        Some(json!({ "name": "  Work  " })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(work["name"], "Work");
    let work_id = work["id"].as_str().unwrap();

    let home = create_page(&app, &cookie, None, "home page").await;
    assert_eq!(home["workspace_id"], "default");
    let (_, job) = json_call(
        &app,
        Method::POST,
        "/api/pages",
        c,
        Some(json!({ "workspace_id": work_id, "title": "job page" })),
    )
    .await;
    assert_eq!(job["workspace_id"], work_id);
    let child = create_page(&app, &cookie, job["id"].as_str(), "job child").await;
    assert_eq!(
        child["workspace_id"], work_id,
        "children inherit the workspace"
    );

    let (_, tree) = json_call(
        &app,
        Method::GET,
        &format!("/api/pages?workspace={work_id}"),
        c,
        None,
    )
    .await;
    let titles: Vec<&str> = tree
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles.len(), 2);
    assert!(!titles.contains(&"home page"));

    let (_, hits) = json_call(
        &app,
        Method::GET,
        "/api/search?q=page&workspace=default",
        c,
        None,
    )
    .await;
    assert_eq!(hits.as_array().unwrap().len(), 1);

    // No moving across workspaces.
    let (status, _) = json_call(
        &app,
        Method::POST,
        &format!("/api/pages/{}/move", home["id"].as_str().unwrap()),
        c,
        Some(json!({ "parent_id": job["id"] })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // A workspace with pages (even trashed ones) cannot be deleted.
    let path = format!("/api/workspaces/{work_id}");
    let (status, _) = json_call(&app, Method::DELETE, &path, c, None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    json_call(
        &app,
        Method::DELETE,
        &format!("/api/pages/{}/permanent", job["id"].as_str().unwrap()),
        c,
        None,
    )
    .await;
    let (status, _) = json_call(&app, Method::DELETE, &path, c, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // Rename works; the default workspace still has pages so it stays.
    let (status, _) = json_call(
        &app,
        Method::PATCH,
        "/api/workspaces/default",
        c,
        Some(json!({ "name": "Home" })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn a_page_moves_to_another_workspace_with_its_subtree() {
    let app = setup().await;
    let cookie = login_ok(&app).await;
    let c = Some(cookie.as_str());

    let (_, work) = json_call(
        &app,
        Method::POST,
        "/api/workspaces",
        c,
        Some(json!({ "name": "Work" })),
    )
    .await;
    let work_id = work["id"].as_str().unwrap();

    let root = create_page(&app, &cookie, None, "root").await;
    let root_id = root["id"].as_str().unwrap();
    let child = create_page(&app, &cookie, Some(root_id), "child").await;
    let trashed = create_page(&app, &cookie, Some(root_id), "trashed").await;
    let trashed_id = trashed["id"].as_str().unwrap();
    json_call(
        &app,
        Method::DELETE,
        &format!("/api/pages/{trashed_id}"),
        c,
        None,
    )
    .await;
    let move_path = format!("/api/pages/{root_id}/move");

    // An unknown workspace is a 404 and leaves the page where it was.
    let (status, _) = json_call(
        &app,
        Method::POST,
        &move_path,
        c,
        Some(json!({ "parent_id": null, "workspace_id": "nope" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, moved) = json_call(
        &app,
        Method::POST,
        &move_path,
        c,
        Some(json!({ "parent_id": null, "workspace_id": work_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{moved}");
    assert_eq!(moved["workspace_id"], work_id);

    let (_, child) = json_call(
        &app,
        Method::GET,
        &format!("/api/pages/{}", child["id"].as_str().unwrap()),
        c,
        None,
    )
    .await;
    assert_eq!(child["workspace_id"], work_id, "children follow");
    let (_, trash) = json_call(
        &app,
        Method::GET,
        &format!("/api/trash?workspace={work_id}"),
        c,
        None,
    )
    .await;
    assert_eq!(trash[0]["id"], trashed_id, "trashed children follow too");
    let (_, home) = json_call(&app, Method::GET, "/api/pages?workspace=default", c, None).await;
    assert!(home.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn google_sign_in_redirects_and_rejects_a_forged_callback() {
    let app = setup().await;

    let request = Request::builder()
        .uri("/api/auth/google")
        .header(header::HOST, "localhost:5173")
        .body(Body::empty())
        .unwrap();
    let (status, headers, _) = send(&app, request).await;
    assert_eq!(status, StatusCode::FOUND);
    let location = headers[header::LOCATION].to_str().unwrap();
    assert!(location.starts_with("https://accounts.google.com/"));
    assert!(location.contains("client_id=test-client"));
    assert!(location
        .contains("redirect_uri=http%3A%2F%2Flocalhost%3A5173%2Fapi%2Fauth%2Fgoogle%2Fcallback"));
    assert!(headers[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .starts_with("note_oauth_state="));

    // No state cookie, or one that does not match: no session, back to login.
    for cookie in [None, Some("note_oauth_state=other")] {
        let mut builder = Request::builder()
            .uri("/api/auth/google/callback?code=abc&state=forged")
            .header(header::HOST, "localhost:5173");
        if let Some(cookie) = cookie {
            builder = builder.header(header::COOKIE, cookie);
        }
        let (status, headers, _) = send(&app, builder.body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::FOUND);
        assert_eq!(headers[header::LOCATION], "/login?error=google");
        assert!(headers
            .get_all(header::SET_COOKIE)
            .iter()
            .all(|value| !value.to_str().unwrap().starts_with("note_session=")));
    }
}

/// A session cookie for a Google account, minus the round trip to Google.
async fn google_session(app: &TestApp, email: &str) -> String {
    let user = auth::google_user(&app.state, email).await.unwrap();
    session_for(app, &user).await
}

#[tokio::test]
async fn each_account_only_reaches_its_own_notebook() {
    let app = setup().await;
    let owner = login_ok(&app).await;
    let secret = create_page(&app, &owner, None, "Owner secret plans").await;
    let secret_id = secret["id"].as_str().unwrap();
    let child = create_page(&app, &owner, Some(secret_id), "Owner child").await;
    let child_id = child["id"].as_str().unwrap();

    // Signing in twice lands on the same user.
    let other = google_session(&app, "me@example.com").await;
    assert_eq!(
        auth::google_user(&app.state, "me@example.com")
            .await
            .unwrap(),
        auth::google_user(&app.state, "me@example.com")
            .await
            .unwrap()
    );

    // A fresh account starts with one empty workspace of its own.
    let (_, workspaces) = json_call(&app, Method::GET, "/api/workspaces", Some(&other), None).await;
    let workspaces = workspaces.as_array().unwrap();
    assert_eq!(workspaces.len(), 1);
    let mine = workspaces[0]["id"].as_str().unwrap();
    assert_ne!(mine, "default");

    for path in [
        "/api/pages",
        "/api/pages?workspace=default",
        "/api/trash?workspace=default",
        "/api/search",
        "/api/search?q=secret",
        "/api/search?q=secret&workspace=default",
    ] {
        let (status, body) = json_call(&app, Method::GET, path, Some(&other), None).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(body, json!([]), "{path}");
    }

    // Somebody else's page or workspace is a 404, for reads and writes alike.
    let own = create_page(&app, &other, None, "Mine").await;
    assert_eq!(own["workspace_id"], mine);
    let own_id = own["id"].as_str().unwrap();
    let page = format!("/api/pages/{secret_id}");
    let denied = [
        (Method::GET, page.clone(), None),
        (
            Method::PATCH,
            page.clone(),
            Some(json!({ "force": true, "title": "pwned" })),
        ),
        (Method::DELETE, page.clone(), None),
        (Method::DELETE, format!("{page}/permanent"), None),
        (Method::POST, format!("{page}/restore"), None),
        (
            Method::POST,
            format!("{page}/move"),
            Some(json!({ "parent_id": null, "workspace_id": mine })),
        ),
        (
            Method::POST,
            format!("/api/pages/{own_id}/move"),
            Some(json!({ "parent_id": null, "workspace_id": "default" })),
        ),
        (
            Method::POST,
            "/api/pages".to_string(),
            Some(json!({ "parent_id": secret_id })),
        ),
        (
            Method::POST,
            "/api/pages".to_string(),
            Some(json!({ "workspace_id": "default" })),
        ),
        (
            Method::PATCH,
            "/api/workspaces/default".to_string(),
            Some(json!({ "name": "pwned" })),
        ),
        (Method::DELETE, "/api/workspaces/default".to_string(), None),
    ];
    for (method, path, body) in denied {
        let label = format!("{method} {path}");
        let (status, _) = json_call(&app, method, &path, Some(&other), body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{label}");
    }
    // Moving under a foreign parent fails on the workspace mismatch instead.
    let (status, _) = json_call(
        &app,
        Method::POST,
        &format!("/api/pages/{own_id}/move"),
        Some(&other),
        Some(json!({ "parent_id": child_id })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // The owner's notebook is untouched, and does not see the other account's.
    let (_, pages) = json_call(&app, Method::GET, "/api/pages", Some(&owner), None).await;
    let titles: Vec<&str> = pages
        .as_array()
        .unwrap()
        .iter()
        .map(|page| page["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles.len(), 2);
    assert!(titles.contains(&"Owner secret plans") && titles.contains(&"Owner child"));
    let (_, workspaces) = json_call(&app, Method::GET, "/api/workspaces", Some(&owner), None).await;
    assert_eq!(workspaces.as_array().unwrap().len(), 1);

    // The other account's only workspace is its last one, whatever the owner has.
    let (status, _) = json_call(
        &app,
        Method::DELETE,
        &format!("/api/workspaces/{mine}"),
        Some(&other),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_secret_is_revealed_once_without_a_session_then_gone() {
    let app = setup().await;
    let cookie = login_ok(&app).await;
    // 12-byte IV + 16-byte tag + 1 byte, base64url without padding.
    let ciphertext = "A".repeat(39);
    let body = json!({ "ciphertext": ciphertext, "ttl_secs": 3600 });

    let (status, _) = json_call(&app, Method::POST, "/api/secrets", None, Some(body.clone())).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    for bad in [
        json!({ "ciphertext": ciphertext, "ttl_secs": 1 }),
        json!({ "ciphertext": ciphertext, "ttl_secs": 8 * 24 * 3600 }),
        json!({ "ciphertext": "not base64!", "ttl_secs": 3600 }),
        json!({ "ciphertext": "AAAA", "ttl_secs": 3600 }),
        json!({ "ciphertext": "A".repeat(64 * 1024 + 4), "ttl_secs": 3600 }),
    ] {
        let (status, _) =
            json_call(&app, Method::POST, "/api/secrets", Some(&cookie), Some(bad)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    let (status, created) = json_call(
        &app,
        Method::POST,
        "/api/secrets",
        Some(&cookie),
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let reveal = format!("/api/secrets/{}/reveal", created["id"].as_str().unwrap());

    // A link preview's GET must not burn the note.
    let (status, _) = json_call(&app, Method::GET, &reveal, None, None).await;
    assert_ne!(status, StatusCode::OK);

    let request = Request::builder()
        .method(Method::POST)
        .uri(&reveal)
        .body(Body::empty())
        .unwrap();
    let (status, headers, bytes) = send(&app, request).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    let revealed: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(revealed["ciphertext"], ciphertext);

    let (status, _) = json_call(&app, Method::POST, &reveal, None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // An expired note is as gone as a revealed one.
    let (_, expired) = json_call(
        &app,
        Method::POST,
        "/api/secrets",
        Some(&cookie),
        Some(body),
    )
    .await;
    sqlx::query("UPDATE secrets SET expires_at = 1")
        .execute(&app.state.db)
        .await
        .unwrap();
    let reveal = format!("/api/secrets/{}/reveal", expired["id"].as_str().unwrap());
    let (status, _) = json_call(&app, Method::POST, &reveal, None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_passphrase_secret_needs_its_proof_and_dies_after_five_wrong_tries() {
    let app = setup().await;
    let cookie = login_ok(&app).await;
    // 32 bytes, base64url: the last character carries only 4 bits.
    let proof = format!("{}A", "B".repeat(42));
    let body = json!({ "ciphertext": "A".repeat(39), "ttl_secs": 3600, "auth": proof });
    let create = |body: Value| {
        json_call(
            &app,
            Method::POST,
            "/api/secrets",
            Some(&cookie),
            Some(body),
        )
    };

    let (status, _) =
        create(json!({ "ciphertext": "A".repeat(39), "ttl_secs": 3600, "auth": "short" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Wrong or missing proofs cost a try each and never release the note.
    let (_, created) = create(body.clone()).await;
    let reveal = format!("/api/secrets/{}/reveal", created["id"].as_str().unwrap());
    let (status, wrong) = json_call(&app, Method::POST, &reveal, None, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(wrong["error"], "wrong_passphrase");
    assert_eq!(wrong["attempts_left"], 4);
    assert!(wrong.get("ciphertext").is_none());

    // A body that is not valid JSON is a bad request, not a spent try.
    let request = Request::builder()
        .method(Method::POST)
        .uri(&reveal)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{not json"))
        .unwrap();
    let (status, _, _) = send(&app, request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, wrong) = json_call(&app, Method::POST, &reveal, None, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(wrong["attempts_left"], 3);

    let (status, right) = json_call(
        &app,
        Method::POST,
        &reveal,
        None,
        Some(json!({ "auth": proof })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{right}");
    assert_eq!(right["ciphertext"], "A".repeat(39));

    // The fifth wrong try deletes it: the right proof is then too late.
    let (_, created) = create(body).await;
    let reveal = format!("/api/secrets/{}/reveal", created["id"].as_str().unwrap());
    for left in (0..5).rev() {
        let guess = json!({ "auth": format!("{}A", "C".repeat(42)) });
        let (status, wrong) = json_call(&app, Method::POST, &reveal, None, Some(guess)).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(wrong["attempts_left"], left);
    }
    let (status, _) = json_call(
        &app,
        Method::POST,
        &reveal,
        None,
        Some(json!({ "auth": proof })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
