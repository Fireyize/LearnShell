//! The LearnShell desktop app: the window, and the commands its screens call.

mod library;

use learnshell_agents::AgentStatus;
use library::{Library, Status};
use serde_json::Value;
use tauri::{Manager, State};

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

#[tauri::command]
async fn connect_server(
    library: State<'_, Library>,
    address: String,
    code: String,
) -> Result<(), String> {
    library.connect(&address, &code).await
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri hands commands their state by value"
)]
fn disconnect_server(library: State<'_, Library>) -> Result<(), String> {
    library.disconnect()
}

/// Moves the data on this computer to the connected server and returns how many projects moved.
#[tauri::command]
async fn move_to_server(library: State<'_, Library>) -> Result<usize, String> {
    library.move_to_server().await
}

/// Starts the desktop app.
///
/// # Panics
/// If the window system cannot start, which leaves nothing to recover.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_dir = app.path().app_data_dir()?;
            let library = tauri::async_runtime::block_on(Library::open(&app_dir))?;
            app.manage(library);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_version,
            detect_agents,
            api,
            seed_local,
            server_status,
            connect_server,
            disconnect_server,
            move_to_server,
        ])
        .run(tauri::generate_context!())
        .expect("the LearnShell window failed to start");
}
