//! The chats: the general one and each project's own. A message is saved first, then the agent
//! answers on this computer, and its answer is saved too, wherever the data lives.

use std::{fmt::Write as _, path::Path};

use chrono::{Local, NaiveDate};
use learnshell_agents::{Agent, Turn};
use serde_json::{Value, json};

use crate::library::Library;

/// What the agents are told, in files the owner can edit. The app text comes after the chat's role.
const APP: &str = include_str!("../prompts/app.md");
const GENERAL: &str = include_str!("../prompts/general.md");
const PROJECT: &str = include_str!("../prompts/project.md");

/// How much of the earlier conversation goes with each message. The oldest part goes first.
const EARLIER_MAX_CHARS: usize = 60_000;

/// What the screens send with a message.
pub struct Message {
    /// `None` for the general chat.
    pub project: Option<String>,
    pub text: String,
    pub agent: Agent,
    pub model: String,
}

/// Saves `message`, lets the agent answer it in `folder`, calls `on_text` with each piece of the
/// answer, and returns the saved answer.
pub async fn send(
    library: &Library,
    folder: &Path,
    message: Message,
    on_text: impl FnMut(&str),
) -> Result<Value, String> {
    let earlier = library
        .request("GET", &messages_path(message.project.as_deref()), None)
        .await?;
    library
        .request(
            "POST",
            "/messages",
            Some(&json!({ "projectId": message.project, "author": "you", "text": message.text })),
        )
        .await?;
    let instructions = instructions(library, message.project.as_deref()).await?;
    let prompt = prompt(earlier.as_array().map_or(&[], Vec::as_slice), &message.text);
    let answer = learnshell_agents::reply(
        &Turn {
            agent: message.agent,
            model: &message.model,
            instructions: &instructions,
            prompt: &prompt,
            folder,
        },
        on_text,
    )
    .await?;
    library
        .request(
            "POST",
            "/messages",
            Some(&json!({
                "projectId": message.project,
                "author": "agent",
                "text": answer,
                "agent": message.agent,
                "model": message.model,
            })),
        )
        .await
}

/// Where one chat's messages are read.
pub fn messages_path(project: Option<&str>) -> String {
    match project {
        Some(id) => format!("/messages?project={}", encoded(id)),
        None => "/messages".into(),
    }
}

/// The chat's role, how LearnShell works, today's date and the learner's projects.
async fn instructions(library: &Library, project: Option<&str>) -> Result<String, String> {
    let categories = library.request("GET", "/categories", None).await?;
    let projects = library.request("GET", "/projects", None).await?;
    let today = Local::now().date_naive();
    let mut text = String::new();
    match project {
        None => {
            text.push_str(GENERAL);
            text.push('\n');
            text.push_str(APP);
            let _ = write!(text, "\n# Today\n\n{}\n", today.format("%A, %-d %B %Y"));
            text.push_str("\n# The learner's projects\n");
            for category in categories.as_array().into_iter().flatten() {
                let _ = write!(text, "\n## {}\n\n", category["name"].as_str().unwrap_or(""));
                for project in projects.as_array().into_iter().flatten() {
                    if project["categoryId"] == category["id"] {
                        let _ = writeln!(text, "- {}", describe(project, today));
                    }
                }
            }
        }
        Some(id) => {
            let project = projects
                .as_array()
                .into_iter()
                .flatten()
                .find(|project| project["id"] == id)
                .ok_or("this project doesn't exist any more")?;
            text.push_str(PROJECT);
            text.push('\n');
            text.push_str(APP);
            let _ = write!(text, "\n# Today\n\n{}\n", today.format("%A, %-d %B %Y"));
            let _ = write!(text, "\n# This project\n\n{}\n", describe(project, today));
        }
    }
    Ok(text)
}

/// One line about a project: its name, goal and exam.
fn describe(project: &Value, today: NaiveDate) -> String {
    let text = |value: &Value| value.as_str().unwrap_or("").trim().to_owned();
    let mut line = text(&project["name"]);
    let goal = text(&project["goal"]);
    if !goal.is_empty() {
        let _ = write!(line, ". Goal: {goal}");
    }
    let exam = &project["exam"];
    if let Some(date) = exam["date"]
        .as_str()
        .and_then(|date| date.parse::<NaiveDate>().ok())
    {
        let days = (date - today).num_days();
        let when = match days {
            0 => "today".to_owned(),
            1 => "tomorrow".to_owned(),
            days if days < 0 => format!("{} days ago", -days),
            days => format!("in {days} days"),
        };
        let _ = write!(line, ". Exam on {} ({when})", date.format("%a %-d %b %Y"));
        for (label, key) in [
            ("format", "format"),
            ("professor", "professor"),
            ("place", "place"),
            ("allowed", "allowed"),
        ] {
            let value = text(&exam[key]);
            if !value.is_empty() {
                let _ = write!(line, "; {label}: {value}");
            }
        }
    }
    line
}

/// The earlier conversation, as much as fits, then the new message.
fn prompt(earlier: &[Value], text: &str) -> String {
    let mut kept = Vec::new();
    let mut size = 0;
    for message in earlier.iter().rev() {
        let who = if message["author"] == "you" {
            "Learner"
        } else {
            "You"
        };
        let entry = format!("{who}: {}", message["text"].as_str().unwrap_or(""));
        size += entry.len();
        if size > EARLIER_MAX_CHARS {
            break;
        }
        kept.push(entry);
    }
    if kept.is_empty() {
        return text.to_owned();
    }
    kept.reverse();
    format!(
        "<earlier_in_this_chat>\n{}\n</earlier_in_this_chat>\n\nThe learner's new message:\n\n{text}",
        kept.join("\n\n")
    )
}

/// Makes a project id safe to put in a query string.
fn encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use learnshell_agents::Agent;
    use serde_json::json;
    use tempfile::TempDir;

    use super::{Message, describe, messages_path, prompt, send};
    use crate::library::Library;

    /// Talks to the real agents on this computer, signed in, so it costs a little usage:
    /// `cargo test -p learnshell-desktop -- --ignored`.
    #[tokio::test]
    #[ignore = "starts the real agents"]
    async fn real_agents_answer_and_both_sides_are_saved() {
        let app_dir = TempDir::new().unwrap();
        let library = Library::open(app_dir.path()).await.unwrap();
        library
            .seed_local(&json!({
                "categories": [{ "id": "c1", "name": "University" }],
                "projects": [{ "id": "ml", "categoryId": "c1", "name": "ML Engineering",
                               "icon": "brain", "color": "#60a5fa", "goal": "Pass the exam",
                               "exam": null }]
            }))
            .await
            .unwrap();
        for (agent, model) in [
            (Agent::ClaudeCode, "haiku"),
            (Agent::Codex, "gpt-6.2-astra"),
        ] {
            let mut pieces = 0;
            let answer = send(
                &library,
                app_dir.path(),
                Message {
                    project: Some("ml".into()),
                    text: "Which project is this chat in? Answer with its name only.".into(),
                    agent,
                    model: model.into(),
                },
                |_| pieces += 1,
            )
            .await
            .unwrap();
            assert!(pieces > 0, "{agent:?} sent its answer");
            assert!(
                answer["text"].as_str().unwrap().contains("ML Engineering"),
                "{agent:?} knew the project: {answer}"
            );
        }
        let chat = library
            .request("GET", "/messages?project=ml", None)
            .await
            .unwrap();
        assert_eq!(chat.as_array().unwrap().len(), 4);
        assert_eq!(chat[1]["model"], "haiku");
    }

    #[test]
    fn the_first_message_goes_alone_and_later_ones_bring_the_chat_along() {
        assert_eq!(prompt(&[], "Hi"), "Hi");
        let earlier = [
            json!({ "author": "you", "text": "What is a gradient?" }),
            json!({ "author": "agent", "text": "The direction of steepest ascent." }),
        ];
        assert_eq!(
            prompt(&earlier, "Why steepest?"),
            "<earlier_in_this_chat>\nLearner: What is a gradient?\n\n\
             You: The direction of steepest ascent.\n</earlier_in_this_chat>\n\n\
             The learner's new message:\n\nWhy steepest?"
        );
    }

    #[test]
    fn a_long_chat_keeps_its_newest_part() {
        let old = json!({ "author": "you", "text": "x".repeat(70_000) });
        let new = json!({ "author": "agent", "text": "recent" });
        let text = prompt(&[old, new], "Hi");
        assert!(text.contains("You: recent"));
        assert!(!text.contains("xxx"));
    }

    #[test]
    fn a_project_line_has_its_goal_and_exam() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        let project = json!({
            "name": "ML Engineering", "goal": "Pass the exam",
            "exam": { "date": "2026-12-14", "professor": "Prof. Keller", "place": "",
                      "format": "Written, 90 min", "allowed": "" }
        });
        assert_eq!(
            describe(&project, today),
            "ML Engineering. Goal: Pass the exam. Exam on Mon 14 Dec 2026 (in 8 days); \
             format: Written, 90 min; professor: Prof. Keller"
        );
        let free = json!({ "name": "Rust", "goal": "", "exam": null });
        assert_eq!(describe(&free, today), "Rust");
    }

    #[test]
    fn project_ids_are_safe_in_the_path() {
        assert_eq!(messages_path(None), "/messages");
        assert_eq!(messages_path(Some("ml")), "/messages?project=ml");
        assert_eq!(messages_path(Some("a b&c")), "/messages?project=a%20b%26c");
    }
}
