//! The LearnShell desktop app: the window, and the commands its screens call.

use learnshell_agents::AgentStatus;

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

/// Starts the desktop app.
///
/// # Panics
/// If the window system cannot start, which leaves nothing to recover.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_version, detect_agents])
        .run(tauri::generate_context!())
        .expect("the LearnShell window failed to start");
}
