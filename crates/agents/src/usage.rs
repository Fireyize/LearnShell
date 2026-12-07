//! How much of the learner's plan an agent has used this week. Claude Code says so with every
//! answer; Codex says so when asked through its app server. Either way the agent's own program
//! answers with its own sign-in, and LearnShell never touches the login.

use std::{process::Stdio, time::Duration};

use serde::Serialize;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::Command,
};

use crate::{Agent, hide_console_window};

/// How long to wait for Codex to say how much it used.
const ASK_TIMEOUT: Duration = Duration::from_secs(20);

/// The share of the week's limit used so far.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Week {
    /// From 0 to 100.
    pub percent: f64,
    /// When the week starts over, in seconds since 1970.
    pub resets_at: Option<i64>,
}

/// The week Claude Code reports in a `rate_limit_event` line.
pub(crate) fn claude_week(event: &Value) -> Option<Week> {
    let week = &event["rate_limit_info"]["unifiedWindows"]["seven_day"];
    Some(Week {
        percent: week["utilization"].as_f64()? * 100.0,
        resets_at: week["resetsAt"].as_i64(),
    })
}

/// Asks `agent` how much of the week it has used. Claude Code only says so with an answer, so for
/// it this is `None`.
///
/// # Errors
/// If Codex isn't installed, can't start, or doesn't answer in time.
pub async fn week(agent: Agent) -> Result<Option<Week>, String> {
    match agent {
        Agent::ClaudeCode => Ok(None),
        Agent::Codex => tokio::time::timeout(ASK_TIMEOUT, codex_week())
            .await
            .map_err(|_| "Codex didn't say how much it used".to_owned())?,
    }
}

async fn codex_week() -> Result<Option<Week>, String> {
    let program = which::which(Agent::Codex.program()).map_err(|_| "Codex isn't installed")?;
    let mut command = Command::new(program);
    command
        .arg("app-server")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    hide_console_window(command.as_std_mut());
    let mut child = command
        .spawn()
        .map_err(|error| format!("couldn't start Codex: {error}"))?;
    let mut stdin = child.stdin.take().ok_or("couldn't talk to Codex")?;
    let requests = [
        json!({ "id": 1, "method": "initialize",
                "params": { "clientInfo": { "name": "learnshell", "version": learnshell_core::VERSION } } }),
        json!({ "method": "initialized" }),
        json!({ "id": 2, "method": "account/rateLimits/read" }),
    ];
    for request in requests {
        stdin
            .write_all(format!("{request}\n").as_bytes())
            .await
            .map_err(|error| format!("couldn't talk to Codex: {error}"))?;
    }
    let stdout = child.stdout.take().ok_or("couldn't talk to Codex")?;
    let mut lines = BufReader::new(stdout).lines();
    while let Some(line) = lines
        .next_line()
        .await
        .map_err(|error| format!("couldn't read Codex's answer: {error}"))?
    {
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if message["id"] == 2 {
            if let Some(error) = message["error"]["message"].as_str() {
                return Err(format!("Codex: {error}"));
            }
            return Ok(codex_week_in(&message["result"]));
        }
    }
    Err("Codex stopped without saying how much it used".into())
}

/// The week in Codex's limits: the window that lasts seven days.
fn codex_week_in(result: &Value) -> Option<Week> {
    let limits = &result["rateLimits"];
    ["primary", "secondary"]
        .into_iter()
        .map(|name| &limits[name])
        .find(|window| window["windowDurationMins"] == 10_080)
        .and_then(|window| {
            Some(Week {
                percent: window["usedPercent"].as_f64()?,
                resets_at: window["resetsAt"].as_i64(),
            })
        })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Week, claude_week, codex_week_in};

    #[test]
    fn claude_code_reports_the_week_with_its_answer() {
        let event = json!({ "type": "rate_limit_event", "rate_limit_info": { "unifiedWindows": {
            "five_hour": { "utilization": 0.12, "resetsAt": 1 },
            "seven_day": { "utilization": 0.44, "resetsAt": 1_796_965_200 }
        }}});
        let week = claude_week(&event).unwrap();
        assert!((week.percent - 44.0).abs() < 1e-9);
        assert_eq!(week.resets_at, Some(1_796_965_200));
        assert_eq!(claude_week(&json!({ "rate_limit_info": {} })), None);
    }

    #[test]
    fn codex_reports_the_seven_day_window() {
        let result = json!({ "rateLimits": {
            "primary": { "usedPercent": 2, "windowDurationMins": 300, "resetsAt": 1 },
            "secondary": { "usedPercent": 60, "windowDurationMins": 10080, "resetsAt": 1_796_888_727 }
        }});
        assert_eq!(
            codex_week_in(&result),
            Some(Week {
                percent: 60.0,
                resets_at: Some(1_796_888_727)
            })
        );
        assert_eq!(codex_week_in(&json!({ "rateLimits": {} })), None);
    }
}
