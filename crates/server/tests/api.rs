use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

const KEY: &str = "test-key-that-is-long-enough-1234";

/// A server on a fresh database in a temporary folder, which lives as long as the returned guard.
async fn server(key: Option<&str>) -> (Router, TempDir) {
    let dir = TempDir::new().unwrap();
    let db = learnshell_server::db::open(dir.path()).await.unwrap();
    (learnshell_server::app(db, key, None), dir)
}

async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    key: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(key) = key {
        request = request.header(header::AUTHORIZATION, format!("Bearer {key}"));
    }
    let body = match body {
        Some(json) => {
            request = request.header(header::CONTENT_TYPE, "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

fn project(category_id: &Value) -> Value {
    json!({
        "categoryId": category_id,
        "name": "ML Engineering",
        "icon": "brain",
        "color": "#60A5FA",
        "goal": "Pass the exam",
        "exam": { "date": "2026-12-14", "professor": "Prof. Keller", "format": "Written, 90 min" }
    })
}

#[tokio::test]
async fn health_is_open_and_reports_the_version() {
    let (app, _dir) = server(Some(KEY)).await;
    let (status, json) = call(&app, "GET", "/health", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["version"], learnshell_core::VERSION);
}

#[tokio::test]
async fn api_needs_the_right_key() {
    let (app, _dir) = server(Some(KEY)).await;
    assert_eq!(
        call(&app, "GET", "/api/categories", None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/categories",
            Some("wrong-key-that-is-long-enough-123"),
            None
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&app, "GET", "/api/categories", Some(KEY), None)
            .await
            .0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn categories_are_listed_in_creation_order() {
    let (app, _dir) = server(None).await;
    for name in ["University", "Programming"] {
        let (status, _) = call(
            &app,
            "POST",
            "/api/categories",
            None,
            Some(json!({ "name": name })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
    }
    let (_, list) = call(&app, "GET", "/api/categories", None, None).await;
    assert_eq!(list[0]["name"], "University");
    assert_eq!(list[1]["name"], "Programming");
    assert_eq!(list[1]["position"], 1);
}

#[tokio::test]
async fn project_round_trip() {
    let (app, _dir) = server(None).await;
    let (_, category) = call(
        &app,
        "POST",
        "/api/categories",
        None,
        Some(json!({ "name": "University" })),
    )
    .await;

    let (status, created) = call(
        &app,
        "POST",
        "/api/projects",
        None,
        Some(project(&category["id"])),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["color"], "#60a5fa");
    assert_eq!(created["exam"]["date"], "2026-12-14");
    assert_eq!(created["exam"]["place"], "");

    let uri = format!("/api/projects/{}", created["id"].as_str().unwrap());
    let mut changed = project(&category["id"]);
    changed["exam"] = Value::Null;
    let (status, updated) = call(&app, "PUT", &uri, None, Some(changed)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(updated["exam"].is_null());

    assert_eq!(
        call(&app, "DELETE", &uri, None, None).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        call(&app, "GET", &uri, None, None).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn bad_projects_are_rejected() {
    let (app, _dir) = server(None).await;
    let (_, category) = call(
        &app,
        "POST",
        "/api/categories",
        None,
        Some(json!({ "name": "University" })),
    )
    .await;

    let mut bad_color = project(&category["id"]);
    bad_color["color"] = json!("blue");
    assert_eq!(
        call(&app, "POST", "/api/projects", None, Some(bad_color))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );

    let (status, _) = call(
        &app,
        "POST",
        "/api/projects",
        None,
        Some(project(&json!("missing"))),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn category_with_projects_cannot_be_deleted() {
    let (app, _dir) = server(None).await;
    let (_, category) = call(
        &app,
        "POST",
        "/api/categories",
        None,
        Some(json!({ "name": "University" })),
    )
    .await;
    call(
        &app,
        "POST",
        "/api/projects",
        None,
        Some(project(&category["id"])),
    )
    .await;

    let uri = format!("/api/categories/{}", category["id"].as_str().unwrap());
    assert_eq!(
        call(&app, "DELETE", &uri, None, None).await.0,
        StatusCode::CONFLICT
    );
}

#[tokio::test]
async fn import_keeps_ids_joins_categories_by_name_and_is_all_or_nothing() {
    let (app, _dir) = server(None).await;
    let (_, existing) = call(
        &app,
        "POST",
        "/api/categories",
        None,
        Some(json!({ "name": "University" })),
    )
    .await;

    let mut ml = project(&json!("local-university"));
    ml["id"] = json!("ml");
    let mut rust = project(&json!("local-programming"));
    rust["id"] = json!("rs");
    rust["name"] = json!("Rust");
    let library = json!({
        "categories": [
            { "id": "local-university", "name": "University" },
            { "id": "local-programming", "name": "Programming" }
        ],
        "projects": [ml, rust]
    });
    let (status, _) = call(&app, "POST", "/api/import", None, Some(library.clone())).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (_, categories) = call(&app, "GET", "/api/categories", None, None).await;
    let names: Vec<&str> = categories
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["University", "Programming"]);
    let (_, ml) = call(&app, "GET", "/api/projects/ml", None, None).await;
    assert_eq!(ml["categoryId"], existing["id"]);
    let (_, rust) = call(&app, "GET", "/api/projects/rs", None, None).await;
    assert_eq!(rust["categoryId"], "local-programming");

    // The same projects again: nothing is added, not even the new category.
    let mut again = library;
    again["categories"] = json!([{ "id": "local-other", "name": "Other" }]);
    let (status, _) = call(&app, "POST", "/api/import", None, Some(again)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (_, categories) = call(&app, "GET", "/api/categories", None, None).await;
    assert_eq!(categories.as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn each_chat_keeps_its_own_messages_and_a_project_takes_its_chat_along() {
    let (app, _dir) = server(None).await;
    let (_, category) = call(
        &app,
        "POST",
        "/api/categories",
        None,
        Some(json!({ "name": "University" })),
    )
    .await;
    let (_, ml) = call(
        &app,
        "POST",
        "/api/projects",
        None,
        Some(project(&category["id"])),
    )
    .await;
    let ml_id = ml["id"].as_str().unwrap();

    for (project_id, text) in [(Value::Null, "Hi"), (json!(ml_id), "What is a gradient?")] {
        let (status, message) = call(
            &app,
            "POST",
            "/api/messages",
            None,
            Some(json!({ "projectId": project_id, "author": "you", "text": text })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert!(message["createdAt"].as_str().unwrap().ends_with('Z'));
    }
    let (status, reply) = call(
        &app,
        "POST",
        "/api/messages",
        None,
        Some(json!({
            "projectId": ml_id, "author": "agent", "text": "The direction of steepest ascent.",
            "agent": "claudeCode", "model": "opus"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(reply["model"], "opus");

    let (_, general) = call(&app, "GET", "/api/messages", None, None).await;
    assert_eq!(general.as_array().unwrap().len(), 1);
    assert_eq!(general[0]["text"], "Hi");
    let uri = format!("/api/messages?project={ml_id}");
    let (_, chat) = call(&app, "GET", &uri, None, None).await;
    let authors: Vec<&str> = chat
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["author"].as_str().unwrap())
        .collect();
    assert_eq!(authors, ["you", "agent"]);

    let (status, files) = call(
        &app,
        "POST",
        "/api/messages",
        None,
        Some(json!({ "author": "you", "text": "", "files": ["notes.pdf", "board.png"] })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "files alone are a message");
    assert_eq!(files["files"], json!(["notes.pdf", "board.png"]));

    for bad in [
        json!({ "author": "someone", "text": "Hi" }),
        json!({ "author": "you", "text": "  " }),
        json!({ "author": "you", "text": "Hi", "files": ["../notes.pdf"] }),
        json!({ "author": "you", "text": "Hi", "files": [" "] }),
        json!({ "projectId": "nope", "author": "you", "text": "Hi" }),
    ] {
        let (status, _) = call(&app, "POST", "/api/messages", None, Some(bad)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    call(
        &app,
        "DELETE",
        &format!("/api/projects/{ml_id}"),
        None,
        None,
    )
    .await;
    let (_, chat) = call(&app, "GET", &uri, None, None).await;
    assert_eq!(chat, json!([]));

    let (status, _) = call(&app, "DELETE", "/api/messages", None, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, general) = call(&app, "GET", "/api/messages", None, None).await;
    assert_eq!(general, json!([]));
}

#[tokio::test]
async fn each_lesson_keeps_its_own_messages_apart_from_the_chat() {
    let (app, _dir) = server(None).await;
    let mut ml = project(&json!("c1"));
    ml["id"] = json!("ml");
    let library = json!({ "categories": [{ "id": "c1", "name": "University" }], "projects": [ml] });
    call(&app, "POST", "/api/import", None, Some(library)).await;

    let message = |lesson: &str, text: &str| json!({ "projectId": "ml", "lesson": lesson, "author": "you", "text": text });
    for (lesson, text) in [("Gradient", "Why minus?"), ("Chain rule", "Why multiply?")] {
        let (status, saved) = call(
            &app,
            "POST",
            "/api/lessons/messages",
            None,
            Some(message(lesson, text)),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(saved["lesson"], lesson);
    }
    call(
        &app,
        "POST",
        "/api/messages",
        None,
        Some(json!({ "projectId": "ml", "author": "you", "text": "Hi" })),
    )
    .await;

    let (_, gradient) = call(
        &app,
        "GET",
        "/api/lessons/messages?project=ml&lesson=Gradient",
        None,
        None,
    )
    .await;
    assert_eq!(gradient.as_array().unwrap().len(), 1);
    assert_eq!(gradient[0]["text"], "Why minus?");
    let (_, every) = call(&app, "GET", "/api/lessons/messages?project=ml", None, None).await;
    assert_eq!(every.as_array().unwrap().len(), 2);
    let (_, chat) = call(&app, "GET", "/api/messages?project=ml", None, None).await;
    assert_eq!(
        chat.as_array().unwrap().len(),
        1,
        "lessons stay out of the chat"
    );
    assert_eq!(chat[0]["lesson"], Value::Null);

    let (status, _) = call(&app, "DELETE", "/api/messages?project=ml", None, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, every) = call(&app, "GET", "/api/lessons/messages?project=ml", None, None).await;
    assert_eq!(
        every.as_array().unwrap().len(),
        2,
        "clearing the chat keeps the lessons"
    );

    for (uri, bad) in [
        ("/api/messages", message("Gradient", "Hi")),
        (
            "/api/lessons/messages",
            json!({ "projectId": "ml", "author": "you", "text": "Hi" }),
        ),
        (
            "/api/lessons/messages",
            json!({ "lesson": "Gradient", "author": "you", "text": "Hi" }),
        ),
    ] {
        let (status, _) = call(&app, "POST", uri, None, Some(bad)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    let mut moved = project(&json!("c1"));
    moved["id"] = json!("os");
    let library = json!({
        "categories": [{ "id": "c1", "name": "University" }],
        "projects": [moved],
        "messages": [{ "id": "l1", "projectId": "os", "lesson": "Threads", "author": "agent",
                       "text": "A thread is…", "createdAt": "2026-12-01T10:00:00.000Z" }]
    });
    let (status, _) = call(&app, "POST", "/api/import", None, Some(library)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, threads) = call(
        &app,
        "GET",
        "/api/lessons/messages?project=os&lesson=Threads",
        None,
        None,
    )
    .await;
    assert_eq!(threads[0]["id"], "l1", "a lesson moves with its project");
}

#[tokio::test]
async fn a_new_lesson_keeps_the_old_ones_on_the_idea() {
    let (app, _dir) = server(None).await;
    two_projects(&app).await;
    let say = |lesson: &str, chat: Value, text: &str| json!({ "projectId": "ml", "lesson": lesson, "chatId": chat, "author": "you", "text": text });
    let (_, first) = call(
        &app,
        "POST",
        "/api/lessons/messages",
        None,
        Some(say("Gradient", Value::Null, "Why minus?")),
    )
    .await;
    assert!(
        first["chatId"].is_string(),
        "a lesson message has its lesson"
    );
    call(
        &app,
        "POST",
        "/api/lessons/messages",
        None,
        Some(say("Chain rule", Value::Null, "Why multiply?")),
    )
    .await;

    let fresh = json!({ "projectId": "ml", "lesson": "Gradient" });
    let (status, started) = call(&app, "POST", "/api/lessons", None, Some(fresh.clone())).await;
    assert_eq!(status, StatusCode::OK);
    let (_, again) = call(&app, "POST", "/api/lessons", None, Some(fresh)).await;
    assert_eq!(
        again["id"], started["id"],
        "an empty lesson in use is reused"
    );
    let current = "/api/lessons/messages?project=ml&lesson=Gradient";
    let (_, shown) = call(&app, "GET", current, None, None).await;
    assert_eq!(shown, json!([]), "the new lesson is the one in use");
    call(
        &app,
        "POST",
        "/api/lessons/messages",
        None,
        Some(say("Gradient", Value::Null, "Why steepest?")),
    )
    .await;
    let (_, shown) = call(&app, "GET", current, None, None).await;
    assert_eq!(shown[0]["chatId"], started["id"]);

    let (_, lessons) = call(
        &app,
        "GET",
        "/api/lessons?project=ml&lesson=Gradient",
        None,
        None,
    )
    .await;
    let titles: Vec<&str> = lessons
        .as_array()
        .unwrap()
        .iter()
        .map(|lesson| lesson["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        titles,
        ["Why steepest?", "Why minus?"],
        "last written in first"
    );
    assert_eq!(lessons[0]["lesson"], "Gradient");
    let (_, chats) = call(&app, "GET", "/api/chats?project=ml", None, None).await;
    assert_eq!(chats, json!([]), "lessons aren't chats");

    let old = first["chatId"].as_str().unwrap();
    let uri = format!("/api/lessons/messages?project=ml&lesson=Gradient&chat={old}");
    let (_, earlier) = call(&app, "GET", &uri, None, None).await;
    assert_eq!(earlier[0]["text"], "Why minus?");
    assert_eq!(earlier.as_array().unwrap().len(), 1);
    let (_, every) = call(&app, "GET", "/api/lessons/messages?project=ml", None, None).await;
    assert_eq!(
        every.as_array().unwrap().len(),
        3,
        "every lesson's answers stay readable"
    );
    let uri = format!("/api/messages?project=ml&chat={old}");
    let (_, leaked) = call(&app, "GET", &uri, None, None).await;
    assert_eq!(leaked, json!([]), "a lesson can't be read as a chat");

    for (uri, bad) in [
        (
            "/api/lessons/messages",
            say("Chain rule", json!(old), "Wrong idea"),
        ),
        (
            "/api/messages",
            json!({ "projectId": "ml", "chatId": old, "author": "you", "text": "Hi" }),
        ),
        ("/api/lessons", json!({ "projectId": "ml" })),
    ] {
        let (status, _) = call(&app, "POST", uri, None, Some(bad)).await;
        assert!(status.is_client_error(), "{uri}: {status}");
    }
}

#[tokio::test]
async fn import_keeps_each_lesson_apart() {
    let (app, _dir) = server(None).await;
    let mut os = project(&json!("c1"));
    os["id"] = json!("os");
    let lesson = |id: &str, at: &str| json!({ "id": id, "projectId": "os", "lesson": "Threads", "createdAt": at, "updatedAt": at });
    let message = |id: &str, chat: &str, at: &str| json!({ "id": id, "projectId": "os", "lesson": "Threads", "chatId": chat, "author": "you", "text": id, "createdAt": at });
    let library = json!({
        "categories": [{ "id": "c1", "name": "University" }],
        "projects": [os],
        "chats": [lesson("old", "2026-12-01T10:00:00.000Z"), lesson("new", "2026-12-02T10:00:00.000Z")],
        "messages": [
            message("m1", "old", "2026-12-01T10:00:00.000Z"),
            message("m2", "new", "2026-12-02T10:00:00.000Z"),
        ]
    });
    let (status, _) = call(&app, "POST", "/api/import", None, Some(library)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, lessons) = call(
        &app,
        "GET",
        "/api/lessons?project=os&lesson=Threads",
        None,
        None,
    )
    .await;
    assert_eq!(lessons[0]["id"], "new", "each lesson moves on its own");
    assert_eq!(lessons[1]["id"], "old");
    let (_, shown) = call(
        &app,
        "GET",
        "/api/lessons/messages?project=os&lesson=Threads",
        None,
        None,
    )
    .await;
    assert_eq!(shown[0]["id"], "m2");
}

#[tokio::test]
async fn import_brings_the_chats_along_with_their_times() {
    let (app, _dir) = server(None).await;
    let mut ml = project(&json!("c1"));
    ml["id"] = json!("ml");
    let message = |id: &str, project: Value, at: &str| json!({ "id": id, "projectId": project, "author": "you", "text": "Hi", "createdAt": at });
    let library = json!({
        "categories": [{ "id": "c1", "name": "University" }],
        "projects": [ml],
        "messages": [
            message("m2", json!("ml"), "2026-12-02T10:00:00.000Z"),
            message("m1", json!("ml"), "2026-12-01T10:00:00.000Z"),
            message("m3", Value::Null, "2026-12-03T10:00:00.000Z"),
        ]
    });
    let (status, _) = call(&app, "POST", "/api/import", None, Some(library)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (_, chat) = call(&app, "GET", "/api/messages?project=ml", None, None).await;
    assert_eq!(chat[0]["id"], "m1");
    assert_eq!(chat[0]["createdAt"], "2026-12-01T10:00:00.000Z");
    assert_eq!(chat[0]["files"], json!([]), "older chats have no files");
    assert_eq!(chat[1]["id"], "m2");
    let (_, general) = call(&app, "GET", "/api/messages", None, None).await;
    assert_eq!(general[0]["id"], "m3");
}

/// Two projects, `ml` and `la`, in one category.
async fn two_projects(app: &Router) {
    let mut ml = project(&json!("c1"));
    ml["id"] = json!("ml");
    let mut la = project(&json!("c1"));
    la["id"] = json!("la");
    la["name"] = json!("Linear Algebra");
    let library = json!({
        "categories": [{ "id": "c1", "name": "University" }],
        "projects": [ml, la]
    });
    let (status, _) = call(app, "POST", "/api/import", None, Some(library)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

fn idea(id: &str, title: &str, builds_on: &[&str]) -> Value {
    json!({ "id": id, "title": title, "icon": "sparkle", "buildsOn": builds_on })
}

#[tokio::test]
async fn a_graph_is_replaced_whole_and_keeps_what_is_known_about_its_ideas() {
    let (app, _dir) = server(None).await;
    two_projects(&app).await;
    let (_, graphs) = call(&app, "GET", "/api/graphs", None, None).await;
    assert_eq!(
        graphs.as_array().unwrap().len(),
        2,
        "every project has a graph"
    );
    assert_eq!(graphs[0]["ideas"], json!([]));

    let mut derivatives = idea("derivatives", "Derivatives", &[]);
    derivatives["state"] = json!("solid");
    let first = json!({
        "current": "gd",
        "ideas": [
            derivatives,
            idea("gradient", "Gradient", &["derivatives"]),
            idea("gd", "Gradient descent", &["gradient", "derivatives"]),
        ]
    });
    let (status, graph) = call(&app, "PUT", "/api/projects/ml/graph", None, Some(first)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(graph["projectId"], "ml");
    assert_eq!(
        graph["ideas"][1]["state"], "new",
        "a new idea starts as new"
    );

    // An id may be used again in another project.
    let other = json!({ "ideas": [idea("gradient", "Gradient", &[])] });
    let (status, _) = call(&app, "PUT", "/api/projects/la/graph", None, Some(other)).await;
    assert_eq!(status, StatusCode::OK);

    // The tree is rebuilt: one idea goes, one is new, one is renamed, and the order changes.
    let second = json!({
        "current": null,
        "ideas": [
            idea("gradient", "The gradient", &["derivatives"]),
            idea("derivatives", "Derivatives", &[]),
            idea("lr", "Learning rate", &["gradient"]),
        ]
    });
    let (status, _) = call(&app, "PUT", "/api/projects/ml/graph", None, Some(second)).await;
    assert_eq!(status, StatusCode::OK);
    let (_, graphs) = call(&app, "GET", "/api/graphs", None, None).await;
    let ml = graphs
        .as_array()
        .unwrap()
        .iter()
        .find(|graph| graph["projectId"] == "ml")
        .unwrap();
    assert_eq!(ml["current"], Value::Null);
    let ids: Vec<&str> = ml["ideas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|idea| idea["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["gradient", "derivatives", "lr"]);
    assert_eq!(ml["ideas"][0]["title"], "The gradient");
    assert_eq!(ml["ideas"][0]["buildsOn"], json!(["derivatives"]));
    assert_eq!(
        ml["ideas"][1]["state"], "solid",
        "an idea that stays keeps how well it's held"
    );
    let la = graphs
        .as_array()
        .unwrap()
        .iter()
        .find(|graph| graph["projectId"] == "la")
        .unwrap();
    assert_eq!(
        la["ideas"][0]["title"], "Gradient",
        "the other project is untouched"
    );

    // Deleting the project takes its graph along.
    let (status, _) = call(&app, "DELETE", "/api/projects/ml", None, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, graphs) = call(&app, "GET", "/api/graphs", None, None).await;
    assert_eq!(graphs.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_graph_the_app_could_not_show_is_refused() {
    let (app, _dir) = server(None).await;
    two_projects(&app).await;
    let refused = [
        json!({ "ideas": [idea("a", "A", &[]), idea("a", "Again", &[])] }),
        json!({ "ideas": [idea("a", "A", &["b"])] }),
        json!({ "ideas": [idea("a", "A", &["a"])] }),
        json!({ "ideas": [idea("a", "A", &["c"]), idea("b", "B", &["a"]), idea("c", "C", &["b"])] }),
        json!({ "ideas": [idea("a", "", &[])] }),
        json!({ "current": "b", "ideas": [idea("a", "A", &[])] }),
        json!({ "ideas": [{ "id": "a", "title": "A", "icon": "x", "state": "great" }] }),
    ];
    for graph in refused {
        let (status, _) = call(
            &app,
            "PUT",
            "/api/projects/ml/graph",
            None,
            Some(graph.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{graph}");
    }
    let graph = json!({ "ideas": [idea("a", "A", &[])] });
    let (status, _) = call(&app, "PUT", "/api/projects/nope/graph", None, Some(graph)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn import_brings_the_graphs_along() {
    let (app, _dir) = server(None).await;
    let mut ml = project(&json!("c1"));
    ml["id"] = json!("ml");
    let mut gradient = idea("gradient", "Gradient", &[]);
    gradient["sources"] = json!(["s1"]);
    gradient["questions"] = json!([{ "source": "s1", "format": "open", "text": "Why?" }]);
    let library = json!({
        "categories": [{ "id": "c1", "name": "University" }],
        "projects": [ml],
        "graphs": [{
            "projectId": "ml",
            "current": "gd",
            "ideas": [gradient, idea("gd", "Gradient descent", &["gradient"])]
        }],
        "sources": [{
            "id": "s1", "projectId": "ml", "title": "Lecture 1", "kind": "notes", "text": "Gradients.",
            "position": 0, "createdAt": "2026-12-07T10:00:00Z", "updatedAt": "2026-12-07T10:00:00Z"
        }]
    });
    let (status, _) = call(&app, "POST", "/api/import", None, Some(library)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, graphs) = call(&app, "GET", "/api/graphs", None, None).await;
    assert_eq!(graphs[0]["current"], "gd");
    assert_eq!(graphs[0]["ideas"][1]["buildsOn"], json!(["gradient"]));
    assert_eq!(graphs[0]["ideas"][0]["sources"], json!(["s1"]));
    assert_eq!(graphs[0]["ideas"][0]["questions"][0]["source"], "s1");

    // A graph for a project that isn't there stops the whole import.
    let library = json!({
        "categories": [],
        "projects": [],
        "graphs": [{ "projectId": "elsewhere", "ideas": [] }]
    });
    let (status, _) = call(&app, "POST", "/api/import", None, Some(library)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

fn step(id: &str, title: &str, builds_on: &[&str]) -> Value {
    json!({ "id": id, "title": title, "buildsOn": builds_on })
}

#[tokio::test]
async fn an_ideas_inner_map_is_replaced_whole_and_goes_with_the_idea() {
    let (app, _dir) = server(None).await;
    two_projects(&app).await;
    let graph = json!({ "ideas": [idea("keys", "Keys", &[]), idea("joins", "Joins", &["keys"])] });
    let (status, _) = call(&app, "PUT", "/api/projects/ml/graph", None, Some(graph)).await;
    assert_eq!(status, StatusCode::OK);

    let (status, empty) = call(&app, "GET", "/api/projects/ml/ideas/keys/map", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(empty["steps"], json!([]), "an idea starts without a map");
    assert_eq!(empty["current"], Value::Null);

    let mut rows = step("rows", "A table holds rows", &[]);
    rows["state"] = json!("solid");
    let first = json!({
        "current": "unique",
        "steps": [rows, step("unique", "A key is unique", &["rows"])]
    });
    let (status, map) = call(
        &app,
        "PUT",
        "/api/projects/ml/ideas/keys/map",
        None,
        Some(first),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(map["ideaId"], "keys");
    assert_eq!(map["steps"][1]["state"], "new", "a new step starts as new");

    // The map is rebuilt: a step is split in two, and the one that stays keeps its state.
    let second = json!({
        "current": "pk",
        "steps": [
            step("rows", "A table holds rows", &[]),
            step("unique", "A key picks out one row", &["rows"]),
            step("pk", "One key is the primary key", &["unique"]),
        ]
    });
    let (status, _) = call(
        &app,
        "PUT",
        "/api/projects/ml/ideas/keys/map",
        None,
        Some(second),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, map) = call(&app, "GET", "/api/projects/ml/ideas/keys/map", None, None).await;
    assert_eq!(map["current"], "pk");
    assert_eq!(
        map["steps"][0]["state"], "solid",
        "a step that stays keeps its state"
    );
    assert_eq!(map["steps"][2]["buildsOn"], json!(["unique"]));

    let (_, maps) = call(&app, "GET", "/api/projects/ml/maps", None, None).await;
    assert_eq!(maps.as_array().unwrap().len(), 1, "only ideas with a map");
    assert_eq!(maps[0]["ideaId"], "keys");

    // Reshaping the graph keeps the maps of the ideas that stay; an idea that goes takes its map.
    let graph = json!({ "ideas": [idea("keys", "Primary keys", &[])] });
    call(&app, "PUT", "/api/projects/ml/graph", None, Some(graph)).await;
    let (_, map) = call(&app, "GET", "/api/projects/ml/ideas/keys/map", None, None).await;
    assert_eq!(map["steps"].as_array().unwrap().len(), 3);
    call(
        &app,
        "PUT",
        "/api/projects/ml/graph",
        None,
        Some(json!({ "ideas": [] })),
    )
    .await;
    let (status, _) = call(&app, "GET", "/api/projects/ml/ideas/keys/map", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_map_the_app_could_not_show_is_refused() {
    let (app, _dir) = server(None).await;
    two_projects(&app).await;
    let graph = json!({ "ideas": [idea("keys", "Keys", &[])] });
    call(&app, "PUT", "/api/projects/ml/graph", None, Some(graph)).await;
    let refused = [
        json!({ "steps": [step("a", "A", &[]), step("a", "Again", &[])] }),
        json!({ "steps": [step("a", "A", &["b"])] }),
        json!({ "steps": [step("a", "A", &["a"])] }),
        json!({ "steps": [step("a", "A", &["b"]), step("b", "B", &["a"])] }),
        json!({ "steps": [step("a", " ", &[])] }),
        json!({ "current": "b", "steps": [step("a", "A", &[])] }),
        json!({ "steps": [{ "id": "a", "title": "A", "state": "great" }] }),
    ];
    for map in refused {
        let (status, _) = call(
            &app,
            "PUT",
            "/api/projects/ml/ideas/keys/map",
            None,
            Some(map.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{map}");
    }
    let map = json!({ "steps": [step("a", "A", &[])] });
    let (status, _) = call(
        &app,
        "PUT",
        "/api/projects/ml/ideas/nope/map",
        None,
        Some(map),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = call(&app, "GET", "/api/projects/nope/maps", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn import_brings_the_maps_along() {
    let (app, _dir) = server(None).await;
    let mut ml = project(&json!("c1"));
    ml["id"] = json!("ml");
    let mut rows = step("rows", "A table holds rows", &[]);
    rows["state"] = json!("fading");
    let library = json!({
        "categories": [{ "id": "c1", "name": "University" }],
        "projects": [ml],
        "graphs": [{ "projectId": "ml", "ideas": [idea("keys", "Keys", &[])] }],
        "maps": [{
            "projectId": "ml", "ideaId": "keys", "current": "unique",
            "steps": [rows, step("unique", "A key is unique", &["rows"])]
        }]
    });
    let (status, _) = call(&app, "POST", "/api/import", None, Some(library)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, map) = call(&app, "GET", "/api/projects/ml/ideas/keys/map", None, None).await;
    assert_eq!(map["current"], "unique");
    assert_eq!(map["steps"][0]["state"], "fading");
    assert_eq!(map["steps"][1]["buildsOn"], json!(["rows"]));

    // A map for an idea that isn't there stops the whole import.
    let mut la = project(&json!("c1"));
    la["id"] = json!("la");
    let library = json!({
        "categories": [],
        "projects": [la],
        "maps": [{ "projectId": "la", "ideaId": "nope", "steps": [] }]
    });
    let (status, _) = call(&app, "POST", "/api/import", None, Some(library)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = call(&app, "GET", "/api/projects/la/maps", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "nothing of it was kept");
}

/// A server with a known pairing code, written the way a person might type it.
async fn pairing_server() -> (Router, String, TempDir) {
    let dir = TempDir::new().unwrap();
    let db = learnshell_server::db::open(dir.path()).await.unwrap();
    let code = learnshell_server::pairing::Code::new();
    let typed = code.to_string().to_lowercase();
    (
        learnshell_server::app(db, Some(KEY), Some(code)),
        typed,
        dir,
    )
}

#[tokio::test]
async fn pairing_trades_the_code_once_for_a_device_key() {
    let (app, code, _dir) = pairing_server().await;
    let (status, _) = call(
        &app,
        "POST",
        "/pair",
        None,
        Some(json!({ "code": "AAAA-AAAA", "name": "Laptop" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, paired) = call(
        &app,
        "POST",
        "/pair",
        None,
        Some(json!({ "code": code, "name": "Laptop" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let device_key = paired["key"].as_str().unwrap();
    assert_eq!(
        call(&app, "GET", "/api/categories", Some(device_key), None)
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        call(&app, "GET", "/api/categories", Some(KEY), None)
            .await
            .0,
        StatusCode::OK
    );

    let (status, _) = call(
        &app,
        "POST",
        "/pair",
        None,
        Some(json!({ "code": code, "name": "Phone" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "the code works only once");
}

#[tokio::test]
async fn a_wrong_code_is_answered_slowly_and_the_right_one_still_works() {
    let (app, code, _dir) = pairing_server().await;
    let started = std::time::Instant::now();
    for _ in 0..2 {
        let (status, _) = call(
            &app,
            "POST",
            "/pair",
            None,
            Some(json!({ "code": "AAAA-AAAA", "name": "Guess" })),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    assert!(
        started.elapsed() >= std::time::Duration::from_secs(2),
        "each wrong code costs a second"
    );
    let (status, _) = call(
        &app,
        "POST",
        "/pair",
        None,
        Some(json!({ "code": code, "name": "Laptop" })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "wrong guesses don't use the code up"
    );
}

#[tokio::test]
async fn a_connected_device_shows_the_code_that_pairs_the_next_one() {
    let (app, code, _dir) = pairing_server().await;
    assert_eq!(
        call(&app, "GET", "/api/pairing-code", None, None).await.0,
        StatusCode::UNAUTHORIZED,
        "only connected devices see the code"
    );
    let (_, paired) = call(
        &app,
        "POST",
        "/pair",
        None,
        Some(json!({ "code": code, "name": "Laptop" })),
    )
    .await;
    let laptop_key = paired["key"].as_str().unwrap();

    let (status, shown) = call(&app, "GET", "/api/pairing-code", Some(laptop_key), None).await;
    assert_eq!(status, StatusCode::OK);
    let next = shown["code"].as_str().unwrap().to_owned();
    assert_ne!(next.to_lowercase(), code, "the used code is gone");

    let (status, _) = call(
        &app,
        "POST",
        "/pair",
        None,
        Some(json!({ "code": next, "name": "Phone" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "the shown code pairs a new device");
    let (_, shown) = call(&app, "GET", "/api/pairing-code", Some(laptop_key), None).await;
    assert_ne!(shown["code"], next, "and then a fresh one is shown");
}

#[tokio::test]
async fn a_device_can_remove_its_own_key() {
    let (app, code, _dir) = pairing_server().await;
    let (_, paired) = call(
        &app,
        "POST",
        "/pair",
        None,
        Some(json!({ "code": code, "name": "Laptop" })),
    )
    .await;
    let device_key = paired["key"].as_str().unwrap();
    assert_eq!(
        call(&app, "DELETE", "/api/device", Some(device_key), None)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        call(&app, "GET", "/api/categories", Some(device_key), None)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&app, "GET", "/api/categories", Some(KEY), None)
            .await
            .0,
        StatusCode::OK,
        "the server's own key isn't affected"
    );
}

#[tokio::test]
async fn a_browser_at_the_address_gets_the_connect_page() {
    let (app, _dir) = server(Some(KEY)).await;
    let response = app
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    assert!(String::from_utf8_lossy(&bytes).contains("pairing code"));
}

#[tokio::test]
async fn a_new_chat_keeps_the_old_ones_to_go_back_to() {
    let (app, _dir) = server(None).await;
    two_projects(&app).await;
    let say = |chat: Value, text: &str| json!({ "projectId": "ml", "chatId": chat, "author": "you", "text": text });
    let (_, first) = call(
        &app,
        "POST",
        "/api/messages",
        None,
        Some(say(Value::Null, "Gradients?")),
    )
    .await;
    let (_, answer) = call(
        &app,
        "POST",
        "/api/messages",
        None,
        Some(json!({ "projectId": "ml", "author": "agent", "text": "Slopes.", "tokens": 12_400 })),
    )
    .await;
    assert_eq!(
        answer["chatId"], first["chatId"],
        "a message goes to the chat in use"
    );
    assert_eq!(answer["tokens"], 12_400);

    let (status, fresh) = call(
        &app,
        "POST",
        "/api/chats",
        None,
        Some(json!({ "projectId": "ml" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, again) = call(
        &app,
        "POST",
        "/api/chats",
        None,
        Some(json!({ "projectId": "ml" })),
    )
    .await;
    assert_eq!(again["id"], fresh["id"], "an empty chat in use is reused");
    let (_, shown) = call(&app, "GET", "/api/messages?project=ml", None, None).await;
    assert_eq!(shown, json!([]), "the new chat is the one in use");
    let (_, chats) = call(&app, "GET", "/api/chats?project=ml", None, None).await;
    assert_eq!(
        chats.as_array().unwrap().len(),
        1,
        "an empty chat isn't listed"
    );
    assert_eq!(chats[0]["title"], "Gradients?");

    call(
        &app,
        "POST",
        "/api/messages",
        None,
        Some(say(Value::Null, "Matrices?")),
    )
    .await;
    let (_, chats) = call(&app, "GET", "/api/chats?project=ml", None, None).await;
    let titles: Vec<&str> = chats
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Matrices?", "Gradients?"], "last written in first");

    // Going back to the first chat and writing there makes it the one in use again.
    let old = &first["chatId"];
    let uri = format!("/api/messages?project=ml&chat={}", old.as_str().unwrap());
    let (_, earlier) = call(&app, "GET", &uri, None, None).await;
    assert_eq!(earlier.as_array().unwrap().len(), 2);
    call(
        &app,
        "POST",
        "/api/messages",
        None,
        Some(say(old.clone(), "And steepest?")),
    )
    .await;
    let (_, shown) = call(&app, "GET", "/api/messages?project=ml", None, None).await;
    assert_eq!(shown[2]["text"], "And steepest?");
    let (_, general) = call(&app, "GET", "/api/chats", None, None).await;
    assert_eq!(general, json!([]), "the general chat has its own chats");

    let mut wrong = say(old.clone(), "Hi");
    wrong["projectId"] = json!("la");
    let (status, _) = call(&app, "POST", "/api/messages", None, Some(wrong)).await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a chat belongs to one project"
    );
    let (status, _) = call(
        &app,
        "POST",
        "/api/messages",
        None,
        Some(json!({ "author": "agent", "text": "Hi", "tokens": -1 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn import_keeps_each_chat_apart() {
    let (app, _dir) = server(None).await;
    let mut ml = project(&json!("c1"));
    ml["id"] = json!("ml");
    let chat = |id: &str, at: &str| json!({ "id": id, "projectId": "ml", "createdAt": at, "updatedAt": at });
    let message = |id: &str, chat: &str, at: &str| json!({ "id": id, "projectId": "ml", "chatId": chat, "author": "you", "text": id, "createdAt": at });
    let library = json!({
        "categories": [{ "id": "c1", "name": "University" }],
        "projects": [ml],
        "chats": [chat("old", "2026-12-01T10:00:00.000Z"), chat("new", "2026-12-02T10:00:00.000Z")],
        "messages": [
            message("m1", "old", "2026-12-01T10:00:00.000Z"),
            message("m2", "new", "2026-12-02T10:00:00.000Z"),
        ]
    });
    let (status, _) = call(&app, "POST", "/api/import", None, Some(library)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, chats) = call(&app, "GET", "/api/chats?project=ml", None, None).await;
    assert_eq!(chats[0]["id"], "new");
    assert_eq!(chats[1]["id"], "old");
    let (_, shown) = call(&app, "GET", "/api/messages?project=ml", None, None).await;
    assert_eq!(shown[0]["id"], "m2");
}

#[tokio::test]
async fn a_project_keeps_its_sources_in_order() {
    let (app, _dir) = server(None).await;
    two_projects(&app).await;
    let add = |title: &str, kind: &str, text: String| json!({ "title": title, "kind": kind, "origin": format!("{title}.pdf"), "text": text });
    let mut ids = Vec::new();
    for (title, kind) in [
        ("Lecture 1", "pdf"),
        ("Lecture 2", "slides"),
        ("Notes", "notes"),
    ] {
        let (status, source) = call(
            &app,
            "POST",
            "/api/projects/ml/sources",
            None,
            Some(add(title, kind, format!("The text of {title}."))),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        ids.push(source["id"].as_str().unwrap().to_owned());
    }
    let (_, list) = call(&app, "GET", "/api/projects/ml/sources", None, None).await;
    assert_eq!(list[1]["title"], "Lecture 2");
    assert_eq!(list[1]["chars"], 22);
    assert!(
        list[1].get("text").is_none(),
        "the list leaves the text out"
    );

    let uri = format!("/api/projects/ml/sources/{}", ids[2]);
    let (status, changed) = call(
        &app,
        "PUT",
        &uri,
        None,
        Some(add("Summary", "notes", "Short.".into())),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(changed["text"], "Short.");
    let (_, read) = call(&app, "GET", &uri, None, None).await;
    assert_eq!(read["title"], "Summary");

    let order = json!({ "ids": [ids[2], ids[0], ids[1]] });
    let (status, _) = call(
        &app,
        "PUT",
        "/api/projects/ml/sources/order",
        None,
        Some(order),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, list) = call(&app, "GET", "/api/projects/ml/sources", None, None).await;
    let titles: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Summary", "Lecture 1", "Lecture 2"]);
    let (status, _) = call(
        &app,
        "PUT",
        "/api/projects/ml/sources/order",
        None,
        Some(json!({ "ids": [ids[0]] })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "an order names every source"
    );

    let (status, _) = call(&app, "DELETE", &uri, None, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = call(&app, "GET", &uri, None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, other) = call(&app, "GET", "/api/projects/la/sources", None, None).await;
    assert_eq!(other, json!([]), "each project has its own");

    call(&app, "DELETE", "/api/projects/ml", None, None).await;
    let (status, _) = call(&app, "GET", "/api/projects/ml/sources", None, None).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "the sources go with their project"
    );
}

#[tokio::test]
async fn ideas_keep_their_sources_and_practice_questions() {
    let (app, _dir) = server(None).await;
    two_projects(&app).await;
    let mut ids = Vec::new();
    for (project, title) in [
        ("ml", "Lecture 1"),
        ("ml", "Mock exam"),
        ("la", "Elsewhere"),
    ] {
        let (_, source) = call(
            &app,
            "POST",
            &format!("/api/projects/{project}/sources"),
            None,
            Some(json!({ "title": title, "kind": "notes", "text": title })),
        )
        .await;
        ids.push(source["id"].as_str().unwrap().to_owned());
    }
    let mut chain = idea("chain", "Chain rule", &[]);
    chain["sources"] = json!([ids[0], ids[1], ids[0]]);
    chain["questions"] = json!([
        { "source": ids[1], "format": "multiple choice, one right answer", "text": "What is (f∘g)'?" },
        { "format": "open", "text": "Why does it work?" },
    ]);
    let graph = json!({ "ideas": [chain, idea("gd", "Gradient descent", &["chain"])] });
    let (status, _) = call(&app, "PUT", "/api/projects/ml/graph", None, Some(graph)).await;
    assert_eq!(status, StatusCode::OK);

    let (status, ml) = call(&app, "GET", "/api/projects/ml/graph", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ml["projectId"], "ml");
    assert_eq!(ml["ideas"][0]["sources"], json!([ids[0], ids[1]]));
    assert_eq!(
        ml["ideas"][0]["questions"],
        json!([
            { "source": ids[1], "format": "multiple choice, one right answer", "text": "What is (f∘g)'?" },
            { "source": null, "format": "open", "text": "Why does it work?" },
        ])
    );
    assert_eq!(ml["ideas"][1]["sources"], json!([]));

    // Deleting a source takes its links and its questions along.
    call(
        &app,
        "DELETE",
        &format!("/api/projects/ml/sources/{}", ids[1]),
        None,
        None,
    )
    .await;
    let (_, ml) = call(&app, "GET", "/api/projects/ml/graph", None, None).await;
    assert_eq!(ml["ideas"][0]["sources"], json!([ids[0]]));
    assert_eq!(ml["ideas"][0]["questions"][0]["text"], "Why does it work?");
    assert_eq!(ml["ideas"][0]["questions"].as_array().unwrap().len(), 1);

    // Only the project's own sources can be named.
    for source in [ids[2].as_str(), "nowhere"] {
        let mut chain = idea("chain", "Chain rule", &[]);
        chain["sources"] = json!([source]);
        let graph = json!({ "ideas": [chain] });
        let (status, _) = call(&app, "PUT", "/api/projects/ml/graph", None, Some(graph)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{source}");
    }
    let mut chain = idea("chain", "Chain rule", &[]);
    chain["questions"] = json!([{ "format": "", "text": "Why?" }]);
    let graph = json!({ "ideas": [chain] });
    let (status, _) = call(&app, "PUT", "/api/projects/ml/graph", None, Some(graph)).await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a question needs its format"
    );

    let (status, _) = call(&app, "GET", "/api/projects/none/graph", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_source_must_make_sense_and_may_be_long() {
    let (app, _dir) = server(None).await;
    two_projects(&app).await;
    let add = |title: &str, kind: &str, text: String| json!({ "title": title, "kind": kind, "origin": format!("{title}.pdf"), "text": text });
    for bad in [
        add("", "pdf", String::new()),
        add("X", "book", String::new()),
    ] {
        let (status, _) = call(&app, "POST", "/api/projects/ml/sources", None, Some(bad)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    let (status, _) = call(
        &app,
        "POST",
        "/api/projects/nope/sources",
        None,
        Some(add("X", "pdf", String::new())),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let big = "x".repeat(3_000_000);
    let (status, _) = call(
        &app,
        "POST",
        "/api/projects/ml/sources",
        None,
        Some(add("Book", "pdf", big)),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "a long text fits in one request"
    );
}

#[tokio::test]
async fn import_brings_the_sources_along() {
    let (app, _dir) = server(None).await;
    let mut ml = project(&json!("c1"));
    ml["id"] = json!("ml");
    let source = json!({ "id": "s1", "projectId": "ml", "title": "Lecture 1", "kind": "pdf",
        "origin": "l1.pdf", "text": "Hi", "position": 4,
        "createdAt": "2026-12-01T10:00:00.000Z", "updatedAt": "2026-12-02T10:00:00.000Z" });
    let library = json!({
        "categories": [{ "id": "c1", "name": "University" }],
        "projects": [ml],
        "sources": [source]
    });
    let (status, _) = call(&app, "POST", "/api/import", None, Some(library)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, read) = call(&app, "GET", "/api/projects/ml/sources/s1", None, None).await;
    assert_eq!(read["text"], "Hi");
    assert_eq!(read["updatedAt"], "2026-12-02T10:00:00.000Z");
}

#[tokio::test]
async fn rules_are_added_changed_and_removed_in_order() {
    let (app, _dir) = server(None).await;
    let (_, rules) = call(&app, "GET", "/api/rules", None, None).await;
    assert_eq!(rules, json!([]));
    for (scope, text) in [
        ("lesson", "Give one example first."),
        ("all", "Answer in German."),
    ] {
        let rule = json!({ "scope": scope, "text": format!("  {text} ") });
        let (status, _) = call(&app, "POST", "/api/rules", None, Some(rule)).await;
        assert_eq!(status, StatusCode::CREATED);
    }
    for bad in [
        json!({ "scope": "everyone", "text": "Hi" }),
        json!({ "scope": "all", "text": "  " }),
    ] {
        let (status, _) = call(&app, "POST", "/api/rules", None, Some(bad)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    let (_, rules) = call(&app, "GET", "/api/rules", None, None).await;
    assert_eq!(rules[0]["text"], "Give one example first.");
    assert_eq!(rules[1]["scope"], "all");

    let first = format!("/api/rules/{}", rules[0]["id"].as_str().unwrap());
    let changed = json!({ "scope": "general", "text": "Give two examples first." });
    let (status, rule) = call(&app, "PUT", &first, None, Some(changed)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(rule["scope"], "general");
    assert_eq!(rule["position"], rules[0]["position"], "it keeps its place");
    let (status, _) = call(&app, "DELETE", &first, None, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = call(&app, "DELETE", &first, None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, rules) = call(&app, "GET", "/api/rules", None, None).await;
    assert_eq!(rules.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_proposed_rule_is_marked_saved_or_dismissed_on_its_message() {
    let (app, _dir) = server(None).await;
    let mut ids = Vec::new();
    for (author, text) in [
        ("you", "I didn't like that."),
        ("agent", "<rule scope=\"general\">Ask first.</rule>"),
        ("agent", "<rule scope=\"all\">Be brief.</rule>"),
    ] {
        let message = json!({ "author": author, "text": text });
        let (_, saved) = call(&app, "POST", "/api/messages", None, Some(message)).await;
        assert_eq!(saved["ruleState"], Value::Null);
        ids.push(saved["id"].as_str().unwrap().to_owned());
    }

    let rule = json!({ "scope": "general", "text": "Ask first.", "messageId": ids[1] });
    let (status, _) = call(&app, "POST", "/api/rules", None, Some(rule)).await;
    assert_eq!(status, StatusCode::CREATED);
    let dismissed = Some(json!({ "state": "dismissed" }));
    let path = |id: &str| format!("/api/messages/{id}/rule");
    let (status, _) = call(&app, "PUT", &path(&ids[2]), None, dismissed.clone()).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, messages) = call(&app, "GET", "/api/messages", None, None).await;
    assert_eq!(messages[1]["ruleState"], "saved");
    assert_eq!(messages[2]["ruleState"], "dismissed");

    let (status, _) = call(&app, "PUT", &path(&ids[0]), None, dismissed).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "only an agent proposes rules"
    );
    let wrong = Some(json!({ "state": "maybe" }));
    let (status, _) = call(&app, "PUT", &path(&ids[2]), None, wrong).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let rule = json!({ "scope": "all", "text": "Hi", "messageId": "nothing" });
    let (status, _) = call(&app, "POST", "/api/rules", None, Some(rule)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, rules) = call(&app, "GET", "/api/rules", None, None).await;
    assert_eq!(
        rules.as_array().unwrap().len(),
        1,
        "a rule for a missing message isn't kept"
    );
}

#[tokio::test]
async fn import_brings_the_rules_along() {
    let (app, _dir) = server(None).await;
    let library = json!({
        "categories": [],
        "projects": [],
        "messages": [{ "id": "m1", "author": "agent", "text": "<rule scope=\"all\">Hi</rule>",
                       "ruleState": "saved", "createdAt": "2026-12-01T10:00:00.000Z" }],
        "rules": [{ "id": "r1", "scope": "lesson", "text": "Give one example first.",
                    "position": 3, "createdAt": "2026-12-01T10:00:00.000Z" }]
    });
    let (status, _) = call(&app, "POST", "/api/import", None, Some(library.clone())).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, rules) = call(&app, "GET", "/api/rules", None, None).await;
    assert_eq!(rules, library["rules"]);
    let (_, messages) = call(&app, "GET", "/api/messages", None, None).await;
    assert_eq!(messages[0]["ruleState"], "saved");
}
