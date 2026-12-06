//! Lessons: an agent teaches one idea of a project, one small step at a time, and ends each step
//! with a question it picks itself. Both sides are saved under the idea, so the learner's answers
//! and reasoning stay with it.
//!
//! A lesson's agent starts in the project chat's folder, so it can read the files attached there.

use std::fmt::Write as _;

use chrono::Local;
use learnshell_agents::{Agent, Turn};
use serde_json::{Value, json};

use crate::{
    chat::{self, Folders},
    library::Library,
};

/// How the agent teaches and asks, in a file the owner can edit. The app text comes after it.
const LESSON: &str = include_str!("../prompts/lesson.md");

/// What the agent gets when a lesson has no messages yet.
const START: &str = "Start the lesson.";

/// What the screens send to go on with a lesson.
pub struct Request {
    pub project: String,
    /// The idea the lesson teaches.
    pub lesson: String,
    /// The ideas this one builds on, as the screens describe them.
    pub builds_on: Vec<String>,
    /// The learner's answer or message. `None` starts the lesson, or answers the learner's last
    /// message again if it got no answer.
    pub text: Option<String>,
    pub agent: Agent,
    pub model: String,
}

/// Saves the learner's message, lets the agent answer it, calls `on_text` with each piece of the
/// answer, and returns the saved answer.
pub async fn send(
    library: &Library,
    folders: &Folders,
    request: Request,
    on_text: impl FnMut(&str),
) -> Result<Value, String> {
    let earlier = library
        .request(
            "GET",
            &messages_path(&request.project, &request.lesson),
            None,
        )
        .await?;
    let mut earlier = earlier.as_array().map_or(&[][..], Vec::as_slice);
    let text = match (&request.text, earlier.split_last()) {
        (Some(text), _) => {
            save(library, &request, "you", text).await?;
            text.as_str()
        }
        (None, None) => START,
        // The learner's last message got no answer, for example when the agent failed: try again.
        (None, Some((last, before))) if last["author"] == "you" => {
            earlier = before;
            last["text"].as_str().unwrap_or_default()
        }
        (None, Some(_)) => return Err("the lesson has started already".into()),
    };
    let folder = chat::chat_folder(&folders.chats, Some(&request.project));
    let prompt = chat::prompt(earlier, text, chat::files_note(&folder, &[]).as_deref());
    let instructions = instructions(library, &request).await?;
    let answer = learnshell_agents::reply(
        &Turn {
            agent: request.agent,
            model: &request.model,
            instructions: &instructions,
            prompt: &prompt,
            folder: &folder,
            images: &[],
        },
        on_text,
    )
    .await?;
    save(library, &request, "agent", &answer).await
}

async fn save(
    library: &Library,
    request: &Request,
    author: &str,
    text: &str,
) -> Result<Value, String> {
    let mut message = json!({
        "projectId": request.project, "lesson": request.lesson, "author": author, "text": text
    });
    if author == "agent" {
        message["agent"] = json!(request.agent);
        message["model"] = json!(request.model);
    }
    library
        .request("POST", "/lessons/messages", Some(&message))
        .await
}

/// Where one lesson's messages are read.
pub fn messages_path(project: &str, lesson: &str) -> String {
    format!(
        "{}&lesson={}",
        all_messages_path(project),
        chat::encoded(lesson)
    )
}

/// Where every lesson's messages in a project are read.
pub fn all_messages_path(project: &str) -> String {
    format!("/lessons/messages?project={}", chat::encoded(project))
}

/// How to teach, how LearnShell works, today's date, the project and the idea.
async fn instructions(library: &Library, request: &Request) -> Result<String, String> {
    let projects = library.request("GET", "/projects", None).await?;
    let project = projects
        .as_array()
        .into_iter()
        .flatten()
        .find(|project| project["id"] == request.project.as_str())
        .ok_or("this project doesn't exist any more")?;
    let today = Local::now().date_naive();
    let mut text = format!("{LESSON}\n{}", chat::APP);
    let _ = write!(text, "\n# Today\n\n{}\n", today.format("%A, %-d %B %Y"));
    let _ = write!(
        text,
        "\n# This project\n\n{}\n",
        chat::describe(project, today)
    );
    let _ = write!(text, "\n# This lesson\n\nThe idea: {}\n", request.lesson);
    if !request.builds_on.is_empty() {
        let _ = write!(text, "\nIt builds on: {}\n", request.builds_on.join("; "));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use learnshell_agents::Agent;
    use serde_json::json;
    use tempfile::TempDir;

    use super::{Request, messages_path, send};
    use crate::{chat::Folders, library::Library};

    /// Talks to the real agents on this computer, signed in, so it costs a little usage:
    /// `cargo test -p learnshell-desktop -- --ignored`.
    #[tokio::test]
    #[ignore = "starts the real agents"]
    async fn real_agents_open_a_lesson_with_a_question_and_read_the_answer() {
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
        let folders = Folders {
            chats: app_dir.path().join("chats"),
            pasted: app_dir.path().join("pasted"),
        };
        for (agent, model, lesson) in [
            (Agent::ClaudeCode, "haiku", "Gradient descent"),
            (Agent::Codex, "gpt-6.2-astra", "Learning rate"),
        ] {
            let request = |text: Option<&str>| Request {
                project: "ml".into(),
                lesson: lesson.into(),
                builds_on: vec!["Gradient (solid)".into()],
                text: text.map(Into::into),
                agent,
                model: model.into(),
            };
            let opening = send(&library, &folders, request(None), |_| {})
                .await
                .unwrap();
            let text = opening["text"].as_str().unwrap();
            assert!(
                text.contains("<question kind=\"") && text.trim_end().ends_with("</question>"),
                "{agent:?} ended with a question: {text}"
            );
            assert!(
                send(&library, &folders, request(None), |_| {})
                    .await
                    .is_err(),
                "a lesson starts only once"
            );
            let reply = send(
                &library,
                &folders,
                request(Some("I don't know. My reasoning: no idea yet.")),
                |_| {},
            )
            .await
            .unwrap();
            assert_ne!(reply["text"].as_str().unwrap(), "");
            let saved = library
                .request("GET", &messages_path("ml", lesson), None)
                .await
                .unwrap();
            assert_eq!(saved.as_array().unwrap().len(), 3, "{agent:?}");
        }
    }

    #[test]
    fn lesson_names_are_safe_in_the_path() {
        assert_eq!(
            messages_path("ml", "Chain rule & more"),
            "/lessons/messages?project=ml&lesson=Chain%20rule%20%26%20more"
        );
    }
}
