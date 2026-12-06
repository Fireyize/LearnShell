//! Updates from GitHub Releases. Settings checks when it opens or when asked, and an update
//! installs only when the owner clicks. Tauri's updater checks the download's signature against
//! the public key in `tauri.conf.json` before it installs anything.

use std::sync::Mutex;

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_updater::{Update, UpdaterExt};

/// The update the last check found, kept until the owner installs it.
#[derive(Default)]
pub struct Pending(Mutex<Option<Update>>);

/// What Settings shows about a newer version.
#[derive(Serialize)]
pub struct Available {
    version: String,
}

/// Looks for a newer release. `None` means this is the newest version.
pub async fn check(app: &AppHandle, pending: &Pending) -> Result<Option<Available>, String> {
    let update = app
        .updater()
        .map_err(|error| error.to_string())?
        .check()
        .await
        .map_err(|error| format!("couldn't check for updates: {error}"))?;
    let available = update.as_ref().map(|update| Available {
        version: update.version.clone(),
    });
    *pending.0.lock().expect("update lock") = update;
    Ok(available)
}

/// Downloads and installs the update the last check found, then starts the new version.
pub async fn install(app: &AppHandle, pending: &Pending) -> Result<(), String> {
    // `pnpm dev` runs from the source code, so there is no installed app to replace.
    if cfg!(debug_assertions) {
        return Err("updates install in the installed app, not in pnpm dev".into());
    }
    let update = pending
        .0
        .lock()
        .expect("update lock")
        .take()
        .ok_or("check for updates first")?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|error| format!("the update failed: {error}"))?;
    app.restart()
}
