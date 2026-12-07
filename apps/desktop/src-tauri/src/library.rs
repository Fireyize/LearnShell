//! Where the app's data lives: in a store inside the app on this computer, or on the owner's
//! LearnShell server once one is connected. Every request from the screens goes through here, so
//! the server's access key never reaches them.

use std::{
    path::{Path, PathBuf},
    sync::{
        RwLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    http::{Method, Request, header},
};
use http_body_util::BodyExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tower::ServiceExt;

/// Where the access key is kept in the system's credential store (Windows Credential Manager).
const KEYRING_SERVICE: &str = "LearnShell";
const KEYRING_USER: &str = "server access key";
/// Remembers the server's address next to the local data, also after disconnecting, so connecting
/// again only needs a code. Holds no secret.
const SERVER_FILE: &str = "server.json";

pub struct Library {
    /// The same server code as on the home server, run inside the app without a network port.
    local: Router,
    /// True until the first data has been offered to a local store created on this start.
    local_is_new: AtomicBool,
    server_file: PathBuf,
    server: RwLock<Option<Server>>,
    http: reqwest::Client,
}

#[derive(Clone)]
struct Server {
    address: String,
    key: String,
}

#[derive(Serialize, Deserialize)]
struct SavedServer {
    address: String,
}

/// What Settings shows about where the data lives.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Whether the data lives on the server right now.
    connected: bool,
    /// The connected server, or the last one, to fill in when connecting again.
    address: Option<String>,
    /// Why the connected server can't be used right now.
    problem: Option<String>,
    /// The connected server's version, like `0.1.0`.
    version: Option<String>,
    /// How many projects are still on this computer, ready to move to the server.
    local_projects: usize,
}

impl Library {
    /// Opens the store in `app_dir` and reconnects the server saved there, if any.
    ///
    /// # Errors
    /// If the local database can't be opened or the HTTP client can't start.
    pub async fn open(app_dir: &Path) -> Result<Self, String> {
        let data_dir = app_dir.join("data");
        let local_is_new = !data_dir.join(learnshell_server::db::FILE_NAME).exists();
        let db = learnshell_server::db::open(&data_dir)
            .await
            .map_err(|error| {
                format!("couldn't open the data in {}: {error}", data_dir.display())
            })?;
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|error| error.to_string())?;
        let server_file = app_dir.join(SERVER_FILE);
        let server = saved_server(&server_file);
        Ok(Self {
            local: learnshell_server::app(db, None, None),
            local_is_new: AtomicBool::new(local_is_new),
            server_file,
            server: RwLock::new(server),
            http,
        })
    }

    /// Sends an API request to wherever the data lives. `path` is below `/api`, like `/projects`.
    pub async fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, String> {
        let method = Method::from_bytes(method.as_bytes()).map_err(|error| error.to_string())?;
        match self.server() {
            Some(server) => self.remote(&server, method, path, body).await,
            None => self.local(method, path, body).await,
        }
    }

    /// Fills a store created on this start with `library`, once. Returns whether it did.
    pub async fn seed_local(&self, library: &Value) -> Result<bool, String> {
        if !self.local_is_new.swap(false, Ordering::SeqCst) {
            return Ok(false);
        }
        self.local(Method::POST, "/import", Some(library)).await?;
        Ok(true)
    }

    pub async fn status(&self) -> Result<Status, String> {
        let local_projects = self.local_projects().await?.len();
        let server = self.server();
        let problem = match &server {
            Some(server) => self
                .remote(server, Method::GET, "/categories", None)
                .await
                .err(),
            None => None,
        };
        let version = match &server {
            Some(server) if problem.is_none() => self.version_of(&server.address).await,
            _ => None,
        };
        Ok(Status {
            connected: server.is_some(),
            version,
            address: server
                .map(|server| server.address)
                .or_else(|| saved_address(&self.server_file)),
            problem,
            local_projects,
        })
    }

    /// The version a server reports on its open `/health` route.
    async fn version_of(&self, address: &str) -> Option<String> {
        let health: Value = self
            .http
            .get(format!("{address}/health"))
            .send()
            .await
            .ok()?
            .json()
            .await
            .ok()?;
        health["version"].as_str().map(str::to_owned)
    }

    /// Pairs with the LearnShell server at `address` using the pairing code from its log (or its
    /// access key), then keeps using it. A new, empty server gets this computer's projects right
    /// away, so they never seem to vanish. Returns how many projects moved.
    pub async fn connect(&self, address: &str, code: &str) -> Result<usize, String> {
        let server = self.checked(address, code).await?;
        key_entry()?
            .set_password(&server.key)
            .map_err(|error| format!("couldn't save the key: {error}"))?;
        let saved = serde_json::to_string_pretty(&SavedServer {
            address: server.address.clone(),
        })
        .map_err(|error| error.to_string())?;
        std::fs::write(&self.server_file, saved)
            .map_err(|error| format!("couldn't save the address: {error}"))?;
        self.switch_to(server).await
    }

    /// Keeps the data on `server` from now on, and moves this computer's projects there if the
    /// server has none yet.
    async fn switch_to(&self, server: Server) -> Result<usize, String> {
        *self.server.write().expect("server lock") = Some(server.clone());
        let server_is_empty = self
            .remote(&server, Method::GET, "/projects", None)
            .await?
            .as_array()
            .is_some_and(Vec::is_empty);
        if !server_is_empty || self.local_projects().await?.is_empty() {
            return Ok(0);
        }
        self.move_to_server()
            .await
            .map_err(|error| format!("connected, but moving the projects failed: {error}"))
    }

    /// The server at `address`, once it has answered like a LearnShell server and accepted `code`:
    /// a pairing code, which it trades for a key for this device, or the server's access key.
    async fn checked(&self, address: &str, code: &str) -> Result<Server, String> {
        let code = code.trim();
        if code.is_empty() {
            return Err("enter the pairing code".into());
        }
        let address = normalized(address)?;
        let health: Option<Value> = match self.http.get(format!("{address}/health")).send().await {
            Ok(response) => response.json().await.ok(),
            Err(error) => return Err(unreachable(&error)),
        };
        if health.is_none_or(|health| health["status"] != "ok") {
            return Err("that address doesn't answer like a LearnShell server".into());
        }
        let key = if is_pairing_code(code) {
            self.pair(&address, code).await?
        } else {
            code.to_owned()
        };
        let server = Server { address, key };
        self.remote(&server, Method::GET, "/categories", None)
            .await?;
        Ok(server)
    }

    /// Trades a pairing code for this device's own key.
    async fn pair(&self, address: &str, code: &str) -> Result<String, String> {
        let name = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "LearnShell app".into());
        let response = self
            .http
            .post(format!("{address}/pair"))
            .json(&json!({ "code": code, "name": name }))
            .send()
            .await
            .map_err(|error| unreachable(&error))?;
        let status = response.status().as_u16();
        let bytes = response
            .bytes()
            .await
            .map_err(|error| unreachable(&error))?;
        answer(status, &bytes)?["key"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| "the server didn't send a key".into())
    }

    /// Stops using the server: removes this device's key there and here, so it can't be used
    /// again, and keeps the address for next time. The projects stay on the server; the app goes
    /// back to the data on this computer.
    pub async fn disconnect(&self) -> Result<(), String> {
        if let Some(server) = self.server() {
            // A server that can't be reached keeps the key, but this computer forgets it anyway.
            let _ = self.remote(&server, Method::DELETE, "/device", None).await;
        }
        match key_entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(error) => return Err(format!("couldn't remove the key: {error}")),
        }
        *self.server.write().expect("server lock") = None;
        Ok(())
    }

    /// Moves every category, project, idea graph with its inner maps, source, chat, lesson and rule
    /// on this computer to the connected server, then removes them here. Returns how many projects
    /// moved.
    pub async fn move_to_server(&self) -> Result<usize, String> {
        let server = self.server().ok_or("connect a server first")?;
        let categories = self.local(Method::GET, "/categories", None).await?;
        let projects = self.local_projects().await?;
        let (mut chats, mut messages) = self.local_chats(None).await?;
        let mut lessons = Vec::new();
        for project in &projects {
            let project = id(project)?;
            let (more_chats, more_messages) = self.local_chats(Some(project)).await?;
            chats.extend(more_chats);
            messages.extend(more_messages);
            let (more_lessons, more_messages) = self.local_lessons(project).await?;
            lessons.extend(more_lessons);
            messages.extend(more_messages);
        }
        // An older server would skip the chats and graphs without a word, or file the lessons in
        // the chats or all in one, and they'd be lost here.
        if !chats.is_empty() {
            self.remote(&server, Method::GET, "/chats", None).await?;
        }
        if let Some(lesson) = lessons.first() {
            let path = crate::lesson::lessons_path(
                lesson["projectId"].as_str().unwrap_or_default(),
                lesson["lesson"].as_str().unwrap_or_default(),
            );
            self.remote(&server, Method::GET, &path, None).await?;
        }
        chats.extend(lessons);
        let graphs: Vec<Value> = self
            .local_list("/graphs")
            .await?
            .into_iter()
            .filter(|graph| {
                graph["ideas"]
                    .as_array()
                    .is_some_and(|ideas| !ideas.is_empty())
            })
            .collect();
        if !graphs.is_empty() {
            self.remote(&server, Method::GET, "/graphs", None).await?;
        }
        // An older server would drop which sources each idea was built from, and its questions.
        let linked = graphs.iter().find(|graph| {
            graph["ideas"].as_array().into_iter().flatten().any(|idea| {
                [&idea["sources"], &idea["questions"]]
                    .iter()
                    .any(|list| list.as_array().is_some_and(|list| !list.is_empty()))
            })
        });
        if let Some(graph) = linked {
            let project = graph["projectId"].as_str().unwrap_or_default();
            self.knows(&server, &crate::graph::graph_path(project))
                .await?;
        }
        let mut maps = Vec::new();
        for graph in &graphs {
            let project = graph["projectId"].as_str().unwrap_or_default();
            maps.extend(self.local_list(&crate::map::maps_path(project)).await?);
        }
        // An older server would drop them.
        if let Some(map) = maps.first() {
            let project = map["projectId"].as_str().unwrap_or_default();
            self.knows(&server, &crate::map::maps_path(project)).await?;
        }
        let mut sources = Vec::new();
        for project in &projects {
            let path = format!("{}/texts", crate::knowledge::sources_path(id(project)?));
            sources.extend(self.local_list(&path).await?);
        }
        if let Some(source) = sources.first() {
            let project = source["projectId"].as_str().unwrap_or_default();
            self.knows(&server, &crate::knowledge::sources_path(project))
                .await?;
        }
        let rules = self.local_list("/rules").await?;
        if !rules.is_empty() {
            self.remote(&server, Method::GET, "/rules", None).await?;
        }
        let library = json!({
            "categories": categories, "projects": projects, "graphs": graphs, "maps": maps,
            "sources": sources, "chats": chats, "messages": messages, "rules": rules
        });
        self.remote(&server, Method::POST, "/import", Some(&library))
            .await?;

        // The server holds everything now, so this computer stops keeping a second copy.
        for project in &projects {
            self.local(Method::DELETE, &format!("/projects/{}", id(project)?), None)
                .await?;
        }
        // The general chat and the rules have no project to take them along, so they go on their own.
        self.local(Method::DELETE, "/messages", None).await?;
        for rule in &rules {
            self.local(Method::DELETE, &format!("/rules/{}", id(rule)?), None)
                .await?;
        }
        for category in categories.as_array().into_iter().flatten() {
            self.local(
                Method::DELETE,
                &format!("/categories/{}", id(category)?),
                None,
            )
            .await?;
        }
        Ok(projects.len())
    }

    /// Fails when `server` is too old to have the route `path` of a project. The project isn't on
    /// the server yet, so its own "not found" is fine.
    async fn knows(&self, server: &Server, path: &str) -> Result<(), String> {
        match self.remote(server, Method::GET, path, None).await {
            Err(error) if error == UPDATE_SERVER => Err(error),
            _ => Ok(()),
        }
    }

    /// The web client, for fetching pages.
    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    fn server(&self) -> Option<Server> {
        self.server.read().expect("server lock").clone()
    }

    /// A project's chats on this computer, or the general chat's, with all their messages.
    async fn local_chats(&self, project: Option<&str>) -> Result<(Vec<Value>, Vec<Value>), String> {
        let chats = self.local_list(&crate::chat::chats_path(project)).await?;
        let mut messages = Vec::new();
        for chat in &chats {
            let path = crate::chat::messages_path(project, Some(id(chat)?));
            messages.extend(self.local_list(&path).await?);
        }
        Ok((chats, messages))
    }

    /// Every lesson in a project on this computer, and their messages.
    async fn local_lessons(&self, project: &str) -> Result<(Vec<Value>, Vec<Value>), String> {
        let messages = self
            .local_list(&crate::lesson::all_messages_path(project))
            .await?;
        let mut ideas: Vec<&str> = messages
            .iter()
            .filter_map(|message| message["lesson"].as_str())
            .collect();
        ideas.sort_unstable();
        ideas.dedup();
        let mut lessons = Vec::new();
        for idea in ideas {
            let path = crate::lesson::lessons_path(project, idea);
            lessons.extend(self.local_list(&path).await?);
        }
        Ok((lessons, messages))
    }

    async fn local_projects(&self) -> Result<Vec<Value>, String> {
        self.local_list("/projects").await
    }

    /// A list from the data on this computer.
    async fn local_list(&self, path: &str) -> Result<Vec<Value>, String> {
        match self.local(Method::GET, path, None).await? {
            Value::Array(items) => Ok(items),
            _ => Err("the local data is damaged".into()),
        }
    }

    async fn local(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, String> {
        let request = Request::builder()
            .method(method)
            .uri(format!("/api{path}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
            .map_err(|error| error.to_string())?;
        let response = match self.local.clone().oneshot(request).await {
            Ok(response) => response,
            Err(never) => match never {},
        };
        let status = response.status().as_u16();
        let bytes = response
            .into_body()
            .collect()
            .await
            .map_err(|error| error.to_string())?
            .to_bytes();
        answer(status, &bytes)
    }

    async fn remote(
        &self,
        server: &Server,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, String> {
        let mut request = self
            .http
            .request(method, format!("{}/api{path}", server.address))
            .bearer_auth(&server.key);
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request.send().await.map_err(|error| unreachable(&error))?;
        let status = response.status().as_u16();
        let bytes = response
            .bytes()
            .await
            .map_err(|error| unreachable(&error))?;
        answer(status, &bytes)
    }
}

/// The server saved by an earlier `connect`, if both its address and its key are still there.
fn saved_server(server_file: &Path) -> Option<Server> {
    let address = saved_address(server_file)?;
    let key = key_entry().ok()?.get_password().ok()?;
    Some(Server { address, key })
}

fn saved_address(server_file: &Path) -> Option<String> {
    let saved: SavedServer = serde_json::from_slice(&std::fs::read(server_file).ok()?).ok()?;
    Some(saved.address)
}

fn key_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
        .map_err(|error| format!("the system's credential store isn't available: {error}"))
}

/// Accepts `192.168.1.20:4580` as well as `http://192.168.1.20:4580/`.
fn normalized(address: &str) -> Result<String, String> {
    let address = address.trim();
    let address = if address.contains("://") {
        address.to_owned()
    } else {
        format!("http://{address}")
    };
    let url = reqwest::Url::parse(&address).map_err(|_| "that address isn't valid".to_owned())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("the address must start with http:// or https://".into());
    }
    Ok(address.trim_end_matches('/').to_owned())
}

/// Pairing codes look like `ABCD-2345`; anything longer is taken as the server's access key.
fn is_pairing_code(text: &str) -> bool {
    text.len() <= 9 && text.chars().filter(char::is_ascii_alphanumeric).count() == 8
}

/// What a server too old for a request says.
const UPDATE_SERVER: &str = "the server doesn't know this yet. Update it to the newest version";

/// Whether `error` says the server is too old for what was asked.
pub fn too_old(error: &str) -> bool {
    error == UPDATE_SERVER
}

/// Turns a response into its JSON, or into an error message a person can act on.
fn answer(status: u16, bytes: &[u8]) -> Result<Value, String> {
    if (200..300).contains(&status) {
        if bytes.is_empty() {
            return Ok(Value::Null);
        }
        return serde_json::from_slice(bytes)
            .map_err(|_| "the server sent something that isn't LearnShell data".into());
    }
    if status == 401 {
        return Err("the server doesn't accept this access key".into());
    }
    // The server's own "not found" comes with a message; a bare 404 means it lacks the route.
    if status == 404 && bytes.is_empty() {
        return Err(UPDATE_SERVER.into());
    }
    let message = serde_json::from_slice::<Value>(bytes)
        .ok()
        .and_then(|json| json["error"].as_str().map(str::to_owned));
    Err(message.unwrap_or_else(|| format!("the server answered with status {status}")))
}

fn unreachable(error: &reqwest::Error) -> String {
    if error.is_timeout() || error.is_connect() {
        "can't reach the server".into()
    } else {
        error.to_string()
    }
}

fn id(item: &Value) -> Result<&str, String> {
    item["id"]
        .as_str()
        .ok_or_else(|| "the local data is damaged".into())
}

#[cfg(test)]
mod tests {
    use axum::http::Method;
    use serde_json::{Value, json};
    use tempfile::TempDir;

    use super::{Library, answer, normalized};

    const KEY: &str = "test-key-that-is-long-enough-1234";

    /// A LearnShell server on a free port of this computer, for as long as the test runs, with
    /// its pairing code.
    async fn home_server() -> (String, String, TempDir) {
        let dir = TempDir::new().unwrap();
        let db = learnshell_server::db::open(dir.path()).await.unwrap();
        let code = learnshell_server::pairing::Code::new();
        let typed = code.to_string();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let app = learnshell_server::app(db, Some(KEY), Some(code));
        tokio::spawn(axum::serve(listener, app).into_future());
        (address, typed, dir)
    }

    fn library_data() -> Value {
        json!({
            "categories": [{ "id": "c1", "name": "University" }],
            "projects": [{
                "id": "ml", "categoryId": "c1", "name": "ML Engineering", "icon": "brain",
                "color": "#60a5fa", "goal": "Pass the exam", "exam": null
            }]
        })
    }

    /// Two chats in the project, the general chat, two lessons on an idea and an idea graph with an
    /// inner map, and a rule, all on this computer.
    async fn fill(library: &Library) {
        for (project, text) in [
            (Value::Null, "Hi"),
            (json!("ml"), "An earlier chat"),
            (json!("ml"), "What is a gradient?"),
        ] {
            library
                .request(
                    "POST",
                    "/messages",
                    Some(&json!({ "projectId": project, "author": "you", "text": text })),
                )
                .await
                .unwrap();
            if text == "An earlier chat" {
                let fresh = json!({ "projectId": "ml" });
                library
                    .request("POST", "/chats", Some(&fresh))
                    .await
                    .unwrap();
            }
        }
        for text in ["An earlier lesson", "Why minus?"] {
            library
                .request(
                    "POST",
                    "/lessons/messages",
                    Some(
                        &json!({ "projectId": "ml", "lesson": "Gradient", "author": "you",
                                  "text": text }),
                    ),
                )
                .await
                .unwrap();
            if text == "An earlier lesson" {
                let fresh = json!({ "projectId": "ml", "lesson": "Gradient" });
                library
                    .request("POST", "/lessons", Some(&fresh))
                    .await
                    .unwrap();
            }
        }
        let source = json!({ "title": "Lecture 1", "kind": "slides", "origin": "Lecture 1.pptx",
                             "text": "Gradients." });
        let source = library
            .request("POST", "/projects/ml/sources", Some(&source))
            .await
            .unwrap();
        let graph = json!({ "current": "gd", "ideas": [
            { "id": "gradient", "title": "Gradient", "icon": "compass", "state": "solid",
              "sources": [source["id"]],
              "questions": [{ "source": source["id"], "format": "open", "text": "Why minus?" }] },
            { "id": "gd", "title": "Gradient descent", "icon": "mountain", "buildsOn": ["gradient"] }
        ]});
        library
            .request("PUT", "/projects/ml/graph", Some(&graph))
            .await
            .unwrap();
        let map = json!({ "current": "slope", "steps": [
            { "id": "slope", "title": "A derivative is a slope", "state": "fading" }
        ]});
        library
            .request("PUT", "/projects/ml/ideas/gradient/map", Some(&map))
            .await
            .unwrap();
        let rule = json!({ "scope": "lesson", "text": "Give one example first." });
        library
            .request("POST", "/rules", Some(&rule))
            .await
            .unwrap();
    }

    /// The idea graph, the knowledge base and the inner maps that `fill` made are on the server.
    async fn assert_material_moved(library: &Library) {
        let graphs = library.request("GET", "/graphs", None).await.unwrap();
        assert_eq!(graphs[0]["current"], "gd", "the idea graph moved too");
        assert_eq!(graphs[0]["ideas"][0]["state"], "solid");
        assert_eq!(graphs[0]["ideas"][1]["buildsOn"], json!(["gradient"]));
        let sources = library
            .request("GET", "/projects/ml/sources/texts", None)
            .await
            .unwrap();
        assert_eq!(
            graphs[0]["ideas"][0]["sources"],
            json!([sources[0]["id"]]),
            "each idea's sources moved too"
        );
        assert_eq!(graphs[0]["ideas"][0]["questions"][0]["text"], "Why minus?");
        let map = library
            .request("GET", "/projects/ml/ideas/gradient/map", None)
            .await
            .unwrap();
        assert_eq!(map["current"], "slope", "the inner maps moved too");
        assert_eq!(map["steps"][0]["state"], "fading");
        assert_eq!(
            sources[0]["text"], "Gradients.",
            "the knowledge base moved too"
        );
    }

    #[tokio::test]
    async fn local_data_moves_to_the_server_in_one_step() {
        let (address, code, _server_dir) = home_server().await;
        let app_dir = TempDir::new().unwrap();
        let library = Library::open(app_dir.path()).await.unwrap();
        assert!(library.seed_local(&library_data()).await.unwrap());
        assert!(
            !library.seed_local(&library_data()).await.unwrap(),
            "seeds only once"
        );
        fill(&library).await;

        assert_eq!(
            library
                .checked(&address, "wrong-key-that-is-long-enough-123")
                .await
                .err()
                .unwrap(),
            "the server doesn't accept this access key"
        );
        assert!(
            library.checked(&address, KEY).await.is_ok(),
            "the access key works too"
        );
        let server = library.checked(&address, &code).await.unwrap();
        assert_ne!(server.key, KEY, "pairing gives this device its own key");
        // `switch_to` is what `connect` does after saving the key in the credential store.
        assert_eq!(
            library.switch_to(server.clone()).await.unwrap(),
            1,
            "an empty server gets this computer's projects right away"
        );
        let status = library.status().await.unwrap();
        assert_eq!(status.local_projects, 0);
        assert_eq!(status.version.as_deref(), Some(learnshell_core::VERSION));
        let projects = library.request("GET", "/projects", None).await.unwrap();
        assert_eq!(projects[0]["id"], "ml");
        assert_eq!(projects[0]["name"], "ML Engineering");
        let chat = library
            .request("GET", "/messages?project=ml", None)
            .await
            .unwrap();
        assert_eq!(chat[0]["text"], "What is a gradient?");
        assert_eq!(chat.as_array().unwrap().len(), 1);
        let chats = library
            .request("GET", "/chats?project=ml", None)
            .await
            .unwrap();
        assert_eq!(
            chats[1]["title"], "An earlier chat",
            "earlier chats moved too"
        );
        let lesson = library
            .request("GET", "/lessons/messages?project=ml&lesson=Gradient", None)
            .await
            .unwrap();
        assert_eq!(lesson[0]["text"], "Why minus?", "the lesson moved too");
        let lessons = library
            .request("GET", "/lessons?project=ml&lesson=Gradient", None)
            .await
            .unwrap();
        assert_eq!(
            lessons[1]["title"], "An earlier lesson",
            "earlier lessons moved too"
        );
        assert_material_moved(&library).await;
        let rules = library.request("GET", "/rules", None).await.unwrap();
        assert_eq!(
            rules[0]["text"], "Give one example first.",
            "the rules moved too"
        );
        assert_eq!(
            library.local(Method::GET, "/rules", None).await.unwrap(),
            json!([]),
            "the rules left this computer too"
        );
        let general = library.request("GET", "/messages", None).await.unwrap();
        assert_eq!(general[0]["text"], "Hi");
        assert_eq!(
            library.local(Method::GET, "/messages", None).await.unwrap(),
            json!([]),
            "the general chat left this computer too"
        );

        // A second computer with its own projects leaves them in place on a server that has data.
        let other_dir = TempDir::new().unwrap();
        let other = Library::open(other_dir.path()).await.unwrap();
        other
            .seed_local(&json!({
                "categories": [{ "id": "c2", "name": "Programming" }],
                "projects": [{
                    "id": "rs", "categoryId": "c2", "name": "Rust", "icon": "code",
                    "color": "#f97316", "goal": "", "exam": null
                }]
            }))
            .await
            .unwrap();
        assert_eq!(other.switch_to(server).await.unwrap(), 0);
        assert_eq!(other.status().await.unwrap().local_projects, 1);
    }

    #[tokio::test]
    async fn a_wrong_address_says_what_is_wrong() {
        let app_dir = TempDir::new().unwrap();
        let library = Library::open(app_dir.path()).await.unwrap();
        // Port 9 (discard) has nothing listening, so the connection is refused.
        assert_eq!(
            library.checked("127.0.0.1:9", KEY).await.err().unwrap(),
            "can't reach the server"
        );
    }

    #[test]
    fn addresses_get_a_scheme_and_lose_the_trailing_slash() {
        assert_eq!(
            normalized(" 192.168.1.20:4580/ ").unwrap(),
            "http://192.168.1.20:4580"
        );
        assert_eq!(
            normalized("https://learn.example.com").unwrap(),
            "https://learn.example.com"
        );
        assert!(normalized("ftp://example.com").is_err());
        assert!(normalized("http://").is_err());
    }

    #[test]
    fn answers_become_json_or_a_readable_error() {
        assert_eq!(answer(204, b"").unwrap(), serde_json::Value::Null);
        assert_eq!(answer(200, b"[1]").unwrap(), serde_json::json!([1]));
        assert_eq!(
            answer(409, br#"{"error":"the category still has projects"}"#).unwrap_err(),
            "the category still has projects"
        );
        assert_eq!(
            answer(401, b"").unwrap_err(),
            "the server doesn't accept this access key"
        );
        assert_eq!(
            answer(404, b"").unwrap_err(),
            "the server doesn't know this yet. Update it to the newest version"
        );
        assert_eq!(
            answer(404, br#"{"error":"not found"}"#).unwrap_err(),
            "not found"
        );
        assert_eq!(
            answer(502, b"Bad Gateway").unwrap_err(),
            "the server answered with status 502"
        );
    }
}
