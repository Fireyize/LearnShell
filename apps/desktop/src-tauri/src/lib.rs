//! The LearnShell desktop app: the window, and the commands its screens call.

mod chat;
mod dictation;
mod graph;
mod knowledge;
mod lesson;
mod library;
mod map;
mod rules;
mod update;
mod visual;

use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};

use chat::{Folders, Sent};
use dictation::{Dictation, Heard};
use knowledge::Locks;
use learnshell_agents::{Agent, AgentStatus, Model, Progress, usage::Week};
use library::{Library, Status};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{
    AppHandle, Manager, State,
    ipc::{Channel, InvokeBody, Request},
};
use update::{Available, Pending};

/// The app version, shown in settings and used by the update check.
#[tauri::command]
fn app_version() -> &'static str {
    learnshell_core::VERSION
}

/// Reports which agents are installed. Runs on a worker thread because it starts
/// each agent with `--version`.
#[tauri::command]
async fn detect_agents() -> Result<Vec<AgentStatus>, String> {
    tauri::async_runtime::spawn_blocking(learnshell_agents::detect_all)
        .await
        .map_err(|error| error.to_string())
}

/// The models to offer for `agent`.
#[tauri::command]
async fn agent_models(agent: Agent) -> Result<Vec<Model>, String> {
    learnshell_agents::models(agent).await
}

/// One chat's messages, oldest first: `chat`, or the one in use. No project means the general
/// chat.
#[tauri::command]
async fn chat_messages(
    library: State<'_, Library>,
    project: Option<String>,
    chat: Option<String>,
) -> Result<Value, String> {
    let path = chat::messages_path(project.as_deref(), chat.as_deref());
    library.request("GET", &path, None).await
}

/// A project's earlier chats, or the general chat's, last written in first.
#[tauri::command]
async fn chat_list(library: State<'_, Library>, project: Option<String>) -> Result<Value, String> {
    library
        .request("GET", &chat::chats_path(project.as_deref()), None)
        .await
}

/// Starts a fresh chat in a project, or in the general chat, and returns it.
#[tauri::command]
async fn chat_new(library: State<'_, Library>, project: Option<String>) -> Result<Value, String> {
    library
        .request("POST", "/chats", Some(&json!({ "projectId": project })))
        .await
}

/// How much of the week's limit `agent` has used, if it can say without an answer.
#[tauri::command]
async fn agent_week(agent: Agent) -> Result<Option<Week>, String> {
    learnshell_agents::usage::week(agent).await
}

/// Saves the learner's message, lets the agent answer on this computer, sends each piece of the
/// answer and each step through `on_progress` as they arrive, and returns the saved answer.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn chat_send(
    library: State<'_, Library>,
    folders: State<'_, Folders>,
    locks: State<'_, Locks>,
    project: Option<String>,
    chat: Option<String>,
    text: String,
    files: Vec<PathBuf>,
    agent: Agent,
    model: String,
    on_progress: Channel<Progress>,
) -> Result<Sent, String> {
    let message = chat::Message {
        project,
        chat,
        text,
        agent,
        model,
        files,
    };
    chat::send(&library, &folders, &locks, message, |progress| {
        let _ = on_progress.send(progress);
    })
    .await
}

/// One lesson's messages, oldest first: `chat`, or the idea's lesson in use.
#[tauri::command]
async fn lesson_messages(
    library: State<'_, Library>,
    project: String,
    lesson: String,
    chat: Option<String>,
) -> Result<Value, String> {
    let path = lesson::messages_path(&project, &lesson, chat.as_deref());
    library.request("GET", &path, None).await
}

/// An idea's earlier lessons, last written in first.
#[tauri::command]
async fn lesson_list(
    library: State<'_, Library>,
    project: String,
    lesson: String,
) -> Result<Value, String> {
    library
        .request("GET", &lesson::lessons_path(&project, &lesson), None)
        .await
}

/// Starts a fresh lesson on an idea and returns it.
#[tauri::command]
async fn lesson_new(
    library: State<'_, Library>,
    project: String,
    lesson: String,
) -> Result<Value, String> {
    let body = json!({ "projectId": project, "lesson": lesson });
    library.request("POST", "/lessons", Some(&body)).await
}

/// Saves the learner's answer, or starts the lesson without one, lets the agent teach on, sends
/// each piece of its answer and each step through `on_progress` as they arrive, and returns the saved answer.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn lesson_send(
    library: State<'_, Library>,
    folders: State<'_, Folders>,
    locks: State<'_, Locks>,
    project: String,
    lesson: String,
    chat: Option<String>,
    builds_on: Vec<lesson::Prerequisite>,
    text: Option<String>,
    agent: Agent,
    model: String,
    on_progress: Channel<Progress>,
) -> Result<Sent, String> {
    let request = lesson::Request {
        project,
        lesson,
        chat,
        builds_on,
        text,
        agent,
        model,
    };
    lesson::send(&library, &folders, &locks, request, |progress| {
        let _ = on_progress.send(progress);
    })
    .await
}

/// Adds files to a project's knowledge base, in the order given.
#[tauri::command]
async fn sources_add_files(
    library: State<'_, Library>,
    folders: State<'_, Folders>,
    locks: State<'_, Locks>,
    project: String,
    paths: Vec<PathBuf>,
) -> Result<knowledge::Added, String> {
    let _guard = locks.of(&project).lock_owned().await;
    let folder = chat::chat_folder(&folders.chats, Some(&project));
    knowledge::add_files(&library, &folder, &project, paths).await
}

/// Adds a web page or a video to a project's knowledge base.
#[tauri::command]
async fn sources_add_link(
    library: State<'_, Library>,
    locks: State<'_, Locks>,
    project: String,
    url: String,
) -> Result<Value, String> {
    let _guard = locks.of(&project).lock_owned().await;
    knowledge::add_link(&library, library.http(), &project, &url).await
}

/// Adds pasted text to a project's knowledge base.
#[tauri::command]
async fn sources_add_text(
    library: State<'_, Library>,
    locks: State<'_, Locks>,
    project: String,
    text: String,
) -> Result<Value, String> {
    let _guard = locks.of(&project).lock_owned().await;
    knowledge::add_text(&library, &project, &text).await
}

/// A file to attach, checked before it's sent.
#[derive(Serialize)]
struct Attachment {
    path: PathBuf,
    name: String,
    /// Why it can't be attached.
    problem: Option<String>,
    /// Whether it's a picture the window may show.
    image: bool,
}

/// Checks files dropped on a chat.
#[tauri::command]
async fn check_attachments(app: AppHandle, paths: Vec<PathBuf>) -> Result<Vec<Attachment>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        paths
            .into_iter()
            .map(|path| {
                let problem = chat::check(&path).err();
                Attachment {
                    name: path
                        .file_name()
                        .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
                    image: problem.is_none() && is_image_shown(&app, &path),
                    problem,
                    path,
                }
            })
            .collect()
    })
    .await
    .map_err(|error| error.to_string())
}

/// Where the pictures among a chat's attached files are, for the window to show: `None` for a file
/// that isn't one or is gone.
#[tauri::command]
async fn chat_images(
    app: AppHandle,
    folders: State<'_, Folders>,
    project: Option<String>,
    names: Vec<String>,
) -> Result<Vec<Option<PathBuf>>, String> {
    let chats = folders.chats.clone();
    tauri::async_runtime::spawn_blocking(move || {
        names
            .iter()
            .map(|name| {
                chat::attached_image(&chats, project.as_deref(), name)
                    .filter(|path| is_image_shown(&app, path))
            })
            .collect()
    })
    .await
    .map_err(|error| error.to_string())
}

/// Lets the window load the picture at `path`, and only that file, if it is one.
fn is_image_shown(app: &AppHandle, path: &Path) -> bool {
    learnshell_agents::attachments::is_image(path)
        && app.asset_protocol_scope().allow_file(path).is_ok()
}

/// Keeps a file pasted into a chat until it's sent, and returns where it waits. The body is the
/// file; the `file-name` header is its name, percent-encoded.
#[tauri::command]
async fn paste_attachment(
    folders: State<'_, Folders>,
    request: Request<'_>,
) -> Result<PathBuf, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("the pasted file didn't arrive".into());
    };
    let name = request
        .headers()
        .get("file-name")
        .and_then(|name| name.to_str().ok())
        .map_or_else(String::new, chat::safe_file_name);
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let folder = folders.pasted.join(stamp.to_string());
    let path = folder.join(if name.is_empty() {
        "Pasted file".into()
    } else {
        name
    });
    std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(&path, bytes))
        .map_err(|error| format!("couldn't keep the pasted file: {error}"))?;
    Ok(path)
}

/// Starts dictating; each piece of speech arrives through `on_heard` as text.
#[tauri::command]
async fn dictation_start(
    dictation: State<'_, Dictation>,
    on_heard: Channel<Heard>,
) -> Result<(), String> {
    dictation.start(move |heard| {
        let _ = on_heard.send(heard);
    })
}

/// Stops dictating; the speech not written down yet still arrives.
#[tauri::command]
async fn dictation_stop(dictation: State<'_, Dictation>) -> Result<(), String> {
    dictation.stop();
    Ok(())
}

/// Sends a request to the LearnShell API, on this computer or on the connected server.
#[tauri::command]
async fn api(
    library: State<'_, Library>,
    method: String,
    path: String,
    body: Option<Value>,
) -> Result<Value, String> {
    library.request(&method, &path, body.as_ref()).await
}

/// Fills the data on this computer with `library` if it was created on this start.
#[tauri::command]
async fn seed_local(library: State<'_, Library>, data: Value) -> Result<bool, String> {
    library.seed_local(&data).await
}

#[tauri::command]
async fn server_status(library: State<'_, Library>) -> Result<Status, String> {
    library.status().await
}

/// Connects the server and returns how many projects moved there from this computer.
#[tauri::command]
async fn connect_server(
    library: State<'_, Library>,
    address: String,
    code: String,
) -> Result<usize, String> {
    library.connect(&address, &code).await
}

#[tauri::command]
async fn disconnect_server(library: State<'_, Library>) -> Result<(), String> {
    library.disconnect().await
}

/// Moves the data on this computer to the connected server and returns how many projects moved.
#[tauri::command]
async fn move_to_server(library: State<'_, Library>) -> Result<usize, String> {
    library.move_to_server().await
}

/// Looks for a newer release on GitHub. `None` means this is the newest version.
#[tauri::command]
async fn check_update(
    app: AppHandle,
    pending: State<'_, Pending>,
) -> Result<Option<Available>, String> {
    update::check(&app, &pending).await
}

/// Installs the update the last check found and restarts into it.
#[tauri::command]
async fn install_update(app: AppHandle, pending: State<'_, Pending>) -> Result<(), String> {
    update::install(&app, &pending).await
}

/// Runs this copy of the app as the speech engine when it was started as one, and says whether it
/// was.
#[must_use]
pub fn serve_engine() -> bool {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_none_or(|arg| arg != dictation::engine::ARG) {
        return false;
    }
    if let Some(model) = args.next() {
        dictation::engine::serve(Path::new(&model));
    }
    true
}

/// Starts the desktop app.
///
/// # Panics
/// If the window system cannot start, which leaves nothing to recover.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .register_uri_scheme_protocol(visual::SCHEME, |_, _| visual::page())
        .manage(Pending::default())
        .manage(Locks::default())
        .setup(|app| {
            let app_dir = app.path().app_data_dir()?;
            let library = tauri::async_runtime::block_on(Library::open(&app_dir))?;
            app.manage(library);
            // Pasted files that were never sent are gone with the last session.
            let pasted = app_dir.join("pasted");
            let _ = std::fs::remove_dir_all(&pasted);
            app.manage(Dictation::new(app_dir.join("models")));
            app.manage(Folders {
                chats: app_dir.join("agents"),
                pasted,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_version,
            detect_agents,
            agent_models,
            agent_week,
            chat_messages,
            chat_list,
            chat_new,
            chat_send,
            lesson_messages,
            lesson_list,
            lesson_new,
            lesson_send,
            sources_add_files,
            sources_add_link,
            sources_add_text,
            check_attachments,
            chat_images,
            paste_attachment,
            dictation_start,
            dictation_stop,
            api,
            seed_local,
            server_status,
            connect_server,
            disconnect_server,
            move_to_server,
            check_update,
            install_update,
        ])
        .run(tauri::generate_context!())
        .expect("the LearnShell window failed to start");
}
