//! Finds and drives the coding agents LearnShell teaches with.
//!
//! LearnShell never reads, copies or stores an agent's login. It only starts the
//! official program, which uses its own sign-in.

pub mod attachments;
mod reply;
pub mod usage;

use std::{path::Path, process::Command};

use serde::{Deserialize, Serialize};

pub use reply::{Access, Cache, Model, Progress, Reply, Turn, models, reply};

/// A coding agent LearnShell can teach with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Agent {
    ClaudeCode,
    Codex,
}

impl Agent {
    /// Every supported agent, in the order the app shows them.
    pub const ALL: [Self; 2] = [Self::ClaudeCode, Self::Codex];

    /// The command that starts the agent.
    #[must_use]
    pub const fn program(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude",
            Self::Codex => "codex",
        }
    }

    /// The name people know it by.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
        }
    }
}

/// Whether an agent is installed on this machine, and which version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStatus {
    pub agent: Agent,
    pub installed: bool,
    pub version: Option<String>,
}

/// Checks every supported agent. This starts each program with `--version`, so call
/// it off the UI thread.
#[must_use]
pub fn detect_all() -> Vec<AgentStatus> {
    Agent::ALL.into_iter().map(detect).collect()
}

/// Checks one agent by finding its program on `PATH` and asking for its version.
#[must_use]
pub fn detect(agent: Agent) -> AgentStatus {
    let Ok(path) = which::which(agent.program()) else {
        return AgentStatus {
            agent,
            installed: false,
            version: None,
        };
    };
    AgentStatus {
        agent,
        installed: true,
        version: read_version(&path),
    }
}

fn read_version(program: &Path) -> Option<String> {
    let mut command = Command::new(program);
    command.arg("--version");
    hide_console_window(&mut command);
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    parse_version(&String::from_utf8_lossy(&output.stdout))
}

/// Keeps Windows from flashing a console window when the desktop app starts an
/// agent. Agents installed through npm start through a `.cmd` script.
#[cfg(windows)]
fn hide_console_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console_window(_command: &mut Command) {}

/// Pulls the version number out of a `--version` line such as
/// `2.1.337 (Claude Code)` or `codex-cli 0.174.0`.
fn parse_version(output: &str) -> Option<String> {
    output
        .lines()
        .next()?
        .split_whitespace()
        .find(|word| word.starts_with(|c: char| c.is_ascii_digit()) && word.contains('.'))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::parse_version;

    #[test]
    fn parses_claude_code_version() {
        assert_eq!(
            parse_version("2.1.337 (Claude Code)\n").as_deref(),
            Some("2.1.337")
        );
    }

    #[test]
    fn parses_codex_version() {
        assert_eq!(
            parse_version("codex-cli 0.174.0\n").as_deref(),
            Some("0.174.0")
        );
    }

    #[test]
    fn rejects_output_without_a_version() {
        assert_eq!(parse_version("command not found"), None);
        assert_eq!(parse_version(""), None);
    }
}
