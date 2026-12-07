//! Lessons: an agent teaches one idea of a project, one small step at a time, and ends each step
//! with a question it picks itself. Both sides are saved under the idea, so the learner's answers
//! and reasoning stay with it.
//!
//! A lesson's agent starts in the project chat's folder, so it can read the files attached there.

use std::fmt::Write as _;

use chrono::Local;
use learnshell_agents::{Agent, Progress, Turn};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    chat::{self, Folders, Sent},
    knowledge::{self, Locks},
    library::Library,
};

/// How the agent teaches and asks, in a file the owner can edit. The app text comes after it.
const LESSON: &str = include_str!("../prompts/lesson.md");

/// What the agent gets when a lesson has no messages yet.
const START: &str = "Start the lesson.";

/// How much of the learner's earlier answers on one idea the agent gets, newest first.
const SHOWN_MAX: usize = 4_000;

/// What the screens send to go on with a lesson.
pub struct Request {
    pub project: String,
    /// The idea the lesson teaches.
    pub lesson: String,
    /// The ideas this one builds on.
    pub builds_on: Vec<Prerequisite>,
    /// The learner's answer or message. `None` starts the lesson, or answers the learner's last
    /// message again if it got no answer.
    pub text: Option<String>,
    pub agent: Agent,
    pub model: String,
}

/// An idea the lesson's idea builds on.
#[derive(Debug, Deserialize)]
pub struct Prerequisite {
    pub title: String,
    /// How well the learner holds it: `new`, `fading` or `solid`.
    pub state: String,
}

/// Saves the learner's message, lets the agent answer it, calls `on_progress` with each piece of the
/// answer, and returns the saved answer.
pub async fn send(
    library: &Library,
    folders: &Folders,
    locks: &Locks,
    request: Request,
    on_progress: impl FnMut(Progress),
) -> Result<Sent, String> {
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
            save(library, &request, text).await?;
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
    // The sources are laid out fresh unless the project chat's agent is changing them right now;
    // then the lesson reads them as they are.
    let lock = locks.of(&request.project);
    let shelf = match lock.try_lock() {
        Ok(_guard) => knowledge::lay_out(library, &folder, &request.project).await,
        Err(_) => None,
    };
    let context = chat::notes([
        shelf.as_ref().map(|shelf| knowledge::note(shelf, false)),
        chat::files_note(&folder, &[]),
    ]);
    let prompt = chat::prompt(earlier, text, context.as_deref());
    let instructions = instructions(library, &request).await?;
    let reply = learnshell_agents::reply(
        &Turn {
            agent: request.agent,
            model: &request.model,
            instructions: &instructions,
            prompt: &prompt,
            folder: &folder,
            images: &[],
            research: false,
        },
        on_progress,
    )
    .await?;
    let answer = json!({
        "projectId": request.project,
        "lesson": request.lesson,
        "agent": request.agent,
        "model": request.model,
    });
    Sent::save(library, "/lessons/messages", answer, reply).await
}

/// Saves the learner's message in the lesson.
async fn save(library: &Library, request: &Request, text: &str) -> Result<Value, String> {
    let message = json!({
        "projectId": request.project, "lesson": request.lesson, "author": "you", "text": text
    });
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

/// How to teach, how LearnShell works, today's date, the project, the idea, and what the learner
/// showed in the lessons on the ideas it builds on.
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
    if request.builds_on.is_empty() {
        return Ok(text);
    }
    let described: Vec<String> = request
        .builds_on
        .iter()
        .map(|idea| format!("{} ({})", idea.title, idea.state))
        .collect();
    let _ = write!(text, "\nIt builds on: {}\n", described.join("; "));

    let lessons = library
        .request("GET", &all_messages_path(&request.project), None)
        .await?;
    let lessons = lessons.as_array().map_or(&[][..], Vec::as_slice);
    let mut shown = String::new();
    for idea in &request.builds_on {
        let answers = answers_on(lessons, &idea.title, SHOWN_MAX);
        if !answers.is_empty() {
            let _ = write!(shown, "\n## {}\n\n{}\n", idea.title, answers.join("\n\n"));
        }
    }
    if !shown.is_empty() {
        let _ = write!(
            text,
            "\n# What the learner showed on the ideas it builds on\n\n\
             Their answers in earlier lessons, each after the question it answered, oldest first.\n{shown}"
        );
    }
    Ok(text)
}

/// The learner's answers in the lesson on `idea`, each after the question it answered, oldest
/// first. The newest ones are kept, up to about `max` characters.
fn answers_on(messages: &[Value], idea: &str, max: usize) -> Vec<String> {
    let mut answers = Vec::new();
    let mut question = "";
    for message in messages.iter().filter(|message| message["lesson"] == idea) {
        let text = message["text"].as_str().unwrap_or_default().trim();
        if message["author"] == "agent" {
            question = text.rfind("<question").map_or("", |start| &text[start..]);
        } else if !text.is_empty() {
            answers.push(if question.is_empty() {
                format!("Their message: {text}")
            } else {
                format!("{question}\nTheir answer: {text}")
            });
            question = "";
        }
    }
    let mut kept = 0;
    let mut length = 0;
    for answer in answers.iter().rev() {
        length += answer.len();
        if kept > 0 && length > max {
            break;
        }
        kept += 1;
    }
    answers.split_off(answers.len() - kept)
}

#[cfg(test)]
mod tests {
    use learnshell_agents::Agent;
    use serde_json::json;
    use tempfile::TempDir;

    use super::{Prerequisite, Request, answers_on, messages_path, send};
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
                builds_on: vec![Prerequisite {
                    title: "Gradient".into(),
                    state: "solid".into(),
                }],
                text: text.map(Into::into),
                agent,
                model: model.into(),
            };
            let locks = crate::knowledge::Locks::default();
            let opening = send(&library, &folders, &locks, request(None), |_| {})
                .await
                .unwrap();
            let text = opening.message["text"].as_str().unwrap();
            assert!(
                text.contains("<question kind=\"") && text.trim_end().ends_with("</question>"),
                "{agent:?} ended with a question: {text}"
            );
            assert!(
                send(&library, &folders, &locks, request(None), |_| {})
                    .await
                    .is_err(),
                "a lesson starts only once"
            );
            let reply = send(
                &library,
                &folders,
                &locks,
                request(Some("I don't know. My reasoning: no idea yet.")),
                |_| {},
            )
            .await
            .unwrap();
            assert_ne!(reply.message["text"].as_str().unwrap(), "");
            let saved = library
                .request("GET", &messages_path("ml", lesson), None)
                .await
                .unwrap();
            assert_eq!(saved.as_array().unwrap().len(), 3, "{agent:?}");
        }
    }

    #[test]
    fn the_learners_answers_come_with_their_questions_newest_kept() {
        let message = |lesson: &str, author: &str, text: &str| json!({ "lesson": lesson, "author": author, "text": text });
        let messages = [
            message(
                "Gradient",
                "agent",
                "Teaching.\n\n<question kind=\"open\">\nWhy?\n</question>",
            ),
            message("Gradient", "you", "Because it points uphill."),
            message("Chain rule", "you", "Not this lesson."),
            message("Gradient", "agent", "Right. Done, no more questions."),
            message("Gradient", "you", "What about saddles?"),
        ];
        assert_eq!(
            answers_on(&messages, "Gradient", 1_000),
            [
                "<question kind=\"open\">\nWhy?\n</question>\nTheir answer: Because it points uphill.",
                "Their message: What about saddles?",
            ]
        );
        assert_eq!(
            answers_on(&messages, "Gradient", 10),
            ["Their message: What about saddles?"],
            "the newest answer stays even when it's long"
        );
        assert_eq!(
            answers_on(&messages, "Learning rate", 1_000),
            Vec::<String>::new()
        );
    }

    #[test]
    fn lesson_names_are_safe_in_the_path() {
        assert_eq!(
            messages_path("ml", "Chain rule & more"),
            "/lessons/messages?project=ml&lesson=Chain%20rule%20%26%20more"
        );
    }
}
