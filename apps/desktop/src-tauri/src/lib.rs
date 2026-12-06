//! The LearnShell desktop app: the window, and the commands its screens call.

mod chat;
mod library;
mod update;

use std::path::PathBuf;

use learnshell_agents::{Agent, AgentStatus, Model};
use library::{Library, Status};
use serde_json::Value;
use tauri::{AppHandle, Manager, State, ipc::Channel};
use update::{Available, Pending};

/// The empty folder agents start in, so they find none of the owner's projects there.
struct AgentFolder(PathBuf);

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

/// One chat's messages, oldest first. No project means the general chat.
#[tauri::command]
async fn chat_messages(
    library: State<'_, Library>,
    project: Option<String>,
) -> Result<Value, String> {
    library
        .request("GET", &chat::messages_path(project.as_deref()), None)
        .await
}

/// Saves the learner's message, lets the agent answer on this computer, sends each piece of the
/// answer through `on_text` as it arrives, and returns the saved answer.
#[tauri::command]
async fn chat_send(
    library: State<'_, Library>,
    folder: State<'_, AgentFolder>,
    project: Option<String>,
    text: String,
    agent: Agent,
    model: String,
    on_text: Channel<String>,
) -> Result<Value, String> {
    let message = chat::Message {
        project,
        text,
        agent,
        model,
    };
    chat::send(&library, &folder.0, message, |text| {
        let _ = on_text.send(text.to_owned());
    })
    .await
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

/// Starts the desktop app.
///
/// # Panics
/// If the window system cannot start, which leaves nothing to recover.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Pending::default())
        .setup(|app| {
            let app_dir = app.path().app_data_dir()?;
            let library = tauri::async_runtime::block_on(Library::open(&app_dir))?;
            app.manage(library);
            let agent_folder = app_dir.join("agents");
            std::fs::create_dir_all(&agent_folder)?;
            app.manage(AgentFolder(agent_folder));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_version,
            detect_agents,
            agent_models,
            chat_messages,
            chat_send,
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
