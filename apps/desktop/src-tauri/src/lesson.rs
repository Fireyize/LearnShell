//! Lessons: an agent teaches one idea of a project, one small step at a time, and ends each step
//! with a question it picks itself. Both sides are saved under the idea, so the learner's answers
//! and reasoning stay with it. An idea can have many lessons; a new one keeps the earlier ones.
//!
//! A lesson's agent reads the project chat's folder: the knowledge base and the files attached
//! there. A lesson on an idea of the graph also builds and adjusts the idea's inner map; then the
//! agent starts in a folder of its own, where it may write only the map.

use std::{collections::HashMap, fmt::Write as _};

use chrono::Local;
use learnshell_agents::{Access, Agent, Progress, Turn};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    chat::{self, Folders, Sent},
    graph,
    knowledge::{self, Locks},
    library::Library,
    map::{self, Scratch},
    rules,
};

/// How the agent teaches and asks, in a file the owner can edit. The app text comes after it.
const LESSON: &str = include_str!("../prompts/lesson.md");

/// What the agent gets when a lesson has no messages yet.
const START: &str = "Start the lesson.";

/// What the learner is told the agent didn't get when the server is too old.
const MATERIAL: &str = "the material this idea is taught from";
const MAP: &str = "this idea's inner map";

/// How much of the learner's earlier answers on one idea the agent gets, newest first.
const SHOWN_MAX: usize = 4_000;

/// What the screens send to go on with a lesson.
pub struct Request {
    pub project: String,
    /// The idea the lesson teaches.
    pub lesson: String,
    /// Which of the idea's lessons; `None` for the one in use.
    pub chat: Option<String>,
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
            &messages_path(&request.project, &request.lesson, request.chat.as_deref()),
            None,
        )
        .await?;
    let mut earlier = earlier.as_array().map_or(&[][..], Vec::as_slice);
    // The answer goes to the lesson the question went to, even if the learner started another since.
    let (text, chat) = match (&request.text, earlier.split_last()) {
        (Some(text), _) => {
            let mine = save(library, &request, text).await?;
            (text.as_str(), mine["chatId"].clone())
        }
        (None, None) => (START, json!(request.chat)),
        // The learner's last message got no answer, for example when the agent failed: try again.
        (None, Some((last, before))) if last["author"] == "you" => {
            earlier = before;
            (
                last["text"].as_str().unwrap_or_default(),
                last["chatId"].clone(),
            )
        }
        (None, Some(_)) => return Err("the lesson has started already".into()),
    };
    let folder = chat::chat_folder(&folders.chats, Some(&request.project));
    // The sources are laid out fresh unless the project chat's agent is changing them right now;
    // then the lesson reads them as they are.
    let lock = locks.of(&request.project);
    let mut problems = Vec::new();
    let shelf = match lock.try_lock() {
        Ok(_guard) => chat::given(
            knowledge::lay_out(library, &folder, &request.project).await,
            MATERIAL,
            &mut problems,
        ),
        Err(_) => None,
    };
    let mut instructions = instructions(library, &request, &chat, &mut problems).await?;
    let inner_map = in_the_graph(library, &request, &mut instructions, &mut problems).await?;
    let context = chat::notes([
        inner_map
            .as_ref()
            .map(|inner_map| map::lesson_note(&inner_map.map, &folder)),
        shelf.as_ref().map(|shelf| knowledge::note(shelf, false)),
        chat::files_note(&folder, &[]),
    ]);
    let prompt = chat::prompt(earlier, text, context.as_deref());
    problems.dedup();
    let reply = learnshell_agents::reply(
        &Turn {
            agent: request.agent,
            model: &request.model,
            instructions: &instructions,
            prompt: &prompt,
            folder: inner_map
                .as_ref()
                .map_or(&folder, |inner_map| &inner_map.scratch.folder),
            images: &[],
            access: match &inner_map {
                Some(_) => Access::OneFile {
                    file: map::LESSON_FILE,
                    reads: &folder,
                },
                None => Access::Read,
            },
        },
        on_progress,
    )
    .await;
    // The map is taken in even when the answer failed halfway.
    let unsaved = match &inner_map {
        Some(inner_map) => inner_map.take_back(library, &request.project).await.err(),
        None => None,
    };
    let mut reply = reply?;
    // A server too old for something is named on the lesson's first answer only, before the
    // teaching, since the question ends the message.
    let mut notes: Vec<String> = problems
        .into_iter()
        .take(1)
        .filter(|_| earlier.is_empty())
        .collect();
    notes.extend(unsaved.map(|error| format!("couldn't save the inner map: {error}")));
    for problem in notes.iter().rev() {
        reply
            .text
            .insert_str(0, &format!("*LearnShell {problem}*\n\n"));
    }
    let answer = json!({
        "projectId": request.project,
        "lesson": request.lesson,
        "chatId": chat,
        "agent": request.agent,
        "model": request.model,
    });
    Sent::save(library, "/lessons/messages", answer, reply).await
}

/// When the lesson's idea is in the project's graph, adds the other ideas and its material to
/// `instructions`, and returns its inner map.
async fn in_the_graph(
    library: &Library,
    request: &Request,
    instructions: &mut String,
    problems: &mut Vec<String>,
) -> Result<Option<InnerMap>, String> {
    let ideas = chat::given(
        ideas_of(library, &request.project).await,
        MATERIAL,
        problems,
    )
    .unwrap_or_default();
    let Some(idea) = ideas
        .iter()
        .find(|idea| idea["title"] == request.lesson.as_str())
    else {
        return Ok(None);
    };
    instructions.push_str(&scope(&ideas, idea));
    instructions.push_str(&material(library, &request.project, idea).await);
    let id = idea["id"].as_str().unwrap_or_default();
    InnerMap::of(library, &request.project, id, problems).await
}

/// The idea's inner map while the lesson's agent may change it, and the lesson's own folder for it.
struct InnerMap {
    idea: String,
    map: Value,
    scratch: Scratch,
}

impl InnerMap {
    /// The map of the idea with the id `idea`. `None` on a server too old to keep maps, which is
    /// added to `problems`.
    async fn of(
        library: &Library,
        project: &str,
        idea: &str,
        problems: &mut Vec<String>,
    ) -> Result<Option<Self>, String> {
        let read = library
            .request("GET", &map::map_path(project, idea), None)
            .await;
        let Some(map) = chat::given(read, MAP, problems) else {
            return Ok(None);
        };
        Ok(Some(Self {
            idea: idea.to_owned(),
            map,
            scratch: Scratch::new()?,
        }))
    }

    /// Saves the map the agent wrote, if it wrote one.
    async fn take_back(&self, library: &Library, project: &str) -> Result<(), String> {
        map::take_back_lesson(library, &self.scratch.folder, project, &self.idea).await
    }
}

/// Saves the learner's message in the lesson.
async fn save(library: &Library, request: &Request, text: &str) -> Result<Value, String> {
    let message = json!({
        "projectId": request.project, "lesson": request.lesson, "chatId": request.chat,
        "author": "you", "text": text
    });
    library
        .request("POST", "/lessons/messages", Some(&message))
        .await
}

/// Where one lesson's messages are read: `chat`, or the idea's lesson in use.
pub fn messages_path(project: &str, lesson: &str, chat: Option<&str>) -> String {
    let path = format!(
        "{}&lesson={}",
        all_messages_path(project),
        chat::encoded(lesson)
    );
    match chat {
        Some(chat) => format!("{path}&chat={}", chat::encoded(chat)),
        None => path,
    }
}

/// Where an idea's lessons are listed, last written in first.
pub fn lessons_path(project: &str, lesson: &str) -> String {
    format!(
        "/lessons?project={}&lesson={}",
        chat::encoded(project),
        chat::encoded(lesson)
    )
}

/// Where every lesson's messages in a project are read.
pub fn all_messages_path(project: &str) -> String {
    format!("/lessons/messages?project={}", chat::encoded(project))
}

/// How to teach, how LearnShell works, the learner's rules, today's date, the project, the idea, and what the learner
/// showed in the other lessons on it and on the ideas it builds on. `chat` is this lesson.
async fn instructions(
    library: &Library,
    request: &Request,
    chat: &Value,
    problems: &mut Vec<String>,
) -> Result<String, String> {
    let projects = library.request("GET", "/projects", None).await?;
    let project = projects
        .as_array()
        .into_iter()
        .flatten()
        .find(|project| project["id"] == request.project.as_str())
        .ok_or("this project doesn't exist any more")?;
    let today = Local::now().date_naive();
    let mut text = format!("{LESSON}\n{}", chat::APP);
    text.push_str(&rules::section(library, "lesson", problems).await);
    let _ = write!(text, "\n# Today\n\n{}\n", today.format("%A, %-d %B %Y"));
    let _ = write!(
        text,
        "\n# This project\n\n{}\n",
        chat::describe(project, today)
    );
    let _ = write!(text, "\n# This lesson\n\nThe idea: {}\n", request.lesson);
    if !request.builds_on.is_empty() {
        let described: Vec<String> = request
            .builds_on
            .iter()
            .map(|idea| format!("{} ({})", idea.title, idea.state))
            .collect();
        let _ = write!(text, "\nIt builds on: {}\n", described.join("; "));
    }
    text.push_str(&shown_on(library, request, chat).await?);
    Ok(text)
}

/// What the learner showed in the other lessons on this idea, and in the lessons on the ideas it
/// builds on.
async fn shown_on(library: &Library, request: &Request, chat: &Value) -> Result<String, String> {
    let lessons = library
        .request("GET", &all_messages_path(&request.project), None)
        .await?;
    // This lesson's own messages come with the prompt.
    let lessons: Vec<Value> = lessons
        .as_array()
        .into_iter()
        .flatten()
        .filter(|message| message["chatId"] != *chat)
        .cloned()
        .collect();
    let mut text = String::new();
    let answers = answers_on(&lessons, &request.lesson, SHOWN_MAX);
    if !answers.is_empty() {
        let _ = write!(
            text,
            "\n# What the learner showed in earlier lessons on this idea\n\n\
             Their answers, each after the question it answered, oldest first.\n\n{}\n",
            answers.join("\n\n")
        );
    }
    let mut shown = String::new();
    for idea in &request.builds_on {
        let answers = answers_on(&lessons, &idea.title, SHOWN_MAX);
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

/// The ideas of the project's graph. An error on a server from before ideas kept their material.
async fn ideas_of(library: &Library, project: &str) -> Result<Vec<Value>, String> {
    let mut graph = library
        .request("GET", &graph::graph_path(project), None)
        .await?;
    Ok(match graph["ideas"].take() {
        Value::Array(ideas) => ideas,
        _ => Vec::new(),
    })
}

/// The project's other ideas, so the teacher keeps to this one. The ideas it builds on are named
/// already.
fn scope(ideas: &[Value], idea: &Value) -> String {
    let builds_on = |one: &Value, other: &Value| {
        one["buildsOn"]
            .as_array()
            .is_some_and(|ids| ids.contains(&other["id"]))
    };
    let (mut later, mut others) = (Vec::new(), Vec::new());
    for other in ideas {
        let Some(title) = other["title"].as_str() else {
            continue;
        };
        if other["id"] == idea["id"] || builds_on(idea, other) {
            continue;
        }
        if builds_on(other, idea) {
            later.push(title);
        } else {
            others.push(title);
        }
    }
    let mut text = String::new();
    if !later.is_empty() {
        let _ = write!(
            text,
            "\nIdeas that build on it, each taught later in a lesson of its own: {}\n",
            later.join("; ")
        );
    }
    if !others.is_empty() {
        let _ = write!(
            text,
            "\nThe project's other ideas, each taught in a lesson of its own: {}\n",
            others.join("; ")
        );
    }
    text
}

/// The sources the idea was built from and its questions from practice exams, as the graph keeps
/// them, or that no sources are linked to it.
async fn material(library: &Library, project: &str, idea: &Value) -> String {
    let sources = library
        .request("GET", &knowledge::sources_path(project), None)
        .await
        .unwrap_or_default();
    let title = |id: &Value| {
        sources
            .as_array()
            .into_iter()
            .flatten()
            .find(|source| !id.is_null() && source["id"] == *id)
            .and_then(|source| source["title"].as_str())
    };
    let mut text = String::new();
    let built_from: Vec<&str> = idea["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(title)
        .collect();
    let _ = write!(text, "\n# What it's taught from\n\n");
    if built_from.is_empty() {
        text.push_str(
            "The graph links no sources to this idea. Look in the knowledge base for ones that \
             touch it.\n",
        );
    } else {
        let _ = writeln!(
            text,
            "The sources in the knowledge base it was built from: {}",
            built_from.join("; ")
        );
    }
    let questions = idea["questions"].as_array().map_or(&[][..], Vec::as_slice);
    if !questions.is_empty() {
        text.push_str(
            "\n# Practice exam questions on it\n\nPrepare the learner for exactly these, and ask \
             your own questions in the same format.\n",
        );
        for (number, question) in questions.iter().enumerate() {
            let format = question["format"].as_str().unwrap_or_default();
            let _ = write!(text, "\n## Question {} ({format}", number + 1);
            if let Some(source) = title(&question["source"]) {
                let _ = write!(text, "; from {source}");
            }
            let _ = write!(
                text,
                ")\n\n{}\n",
                question["text"].as_str().unwrap_or_default()
            );
        }
    }
    text
}

/// The learner's answers in every lesson on `idea`, each after the question it answered, oldest
/// first. The newest ones are kept, up to about `max` characters.
fn answers_on(messages: &[Value], idea: &str, max: usize) -> Vec<String> {
    let mut answers = Vec::new();
    // The open question in each lesson on the idea: one isn't answered in another, and the learner
    // can go back to an earlier lesson after a newer one.
    let mut questions: HashMap<&str, &str> = HashMap::new();
    for message in messages.iter().filter(|message| message["lesson"] == idea) {
        let text = message["text"].as_str().unwrap_or_default().trim();
        let question = questions
            .entry(message["chatId"].as_str().unwrap_or_default())
            .or_default();
        if message["author"] == "agent" {
            *question = text.rfind("<question").map_or("", |start| &text[start..]);
        } else if !text.is_empty() {
            answers.push(if question.is_empty() {
                format!("Their message: {text}")
            } else {
                format!("{question}\nTheir answer: {text}")
            });
            *question = "";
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

    use super::{
        Prerequisite, Request, answers_on, ideas_of, instructions, lessons_path, material,
        messages_path, scope, send,
    };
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
                chat: None,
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
                .request("GET", &messages_path("ml", lesson, None), None)
                .await
                .unwrap();
            assert_eq!(saved.as_array().unwrap().len(), 3, "{agent:?}");

            // A second lesson on the same idea starts fresh, and the first stays to go back to.
            let fresh = json!({ "projectId": "ml", "lesson": lesson });
            library
                .request("POST", "/lessons", Some(&fresh))
                .await
                .unwrap();
            let second = send(&library, &folders, &locks, request(None), |_| {})
                .await
                .unwrap();
            assert_ne!(second.message["chatId"], saved[0]["chatId"], "{agent:?}");
            let shown = library
                .request("GET", &messages_path("ml", lesson, None), None)
                .await
                .unwrap();
            assert_eq!(shown.as_array().unwrap().len(), 1, "{agent:?}");
            let lessons = library
                .request("GET", &lessons_path("ml", lesson), None)
                .await
                .unwrap();
            assert_eq!(lessons.as_array().unwrap().len(), 2, "{agent:?}");
            assert_eq!(lessons[1]["id"], saved[0]["chatId"], "{agent:?}");
        }
    }

    /// A Databases project with a lecture and an idea, Relational model, built from it.
    async fn relational_model(dir: &std::path::Path) -> Library {
        let library = Library::open(dir).await.unwrap();
        library
            .seed_local(&json!({
                "categories": [{ "id": "c1", "name": "University" }],
                "projects": [{ "id": "db", "categoryId": "c1", "name": "Databases",
                               "icon": "database", "color": "#22d3ee", "goal": "Pass the exam",
                               "exam": null }]
            }))
            .await
            .unwrap();
        let lecture = json!({ "title": "Lecture 2", "kind": "notes",
            "text": "A relation is a table: a set of rows (tuples) with the same named columns \
                     (attributes), each from a domain. A key is a set of attributes whose values \
                     pick out exactly one row. The primary key is the key chosen to identify rows; \
                     a foreign key is a column that refers to another relation's primary key." });
        let lecture = library
            .request("POST", "/projects/db/sources", Some(&lecture))
            .await
            .unwrap();
        let graph = json!({ "ideas": [
            { "id": "tables", "title": "Tables", "icon": "table", "state": "solid" },
            { "id": "relational", "title": "Relational model", "icon": "table",
              "buildsOn": ["tables"], "sources": [lecture["id"]] }
        ]});
        library
            .request("PUT", "/projects/db/graph", Some(&graph))
            .await
            .unwrap();
        library
    }

    /// Talks to the real agents too: a first lesson on an idea of the graph opens with its goal
    /// and writes the idea's inner map before teaching, with the goal as its last step; it can't
    /// write the sources; a later lesson goes on from the map.
    #[tokio::test]
    #[ignore = "starts the real agents"]
    async fn real_agents_build_an_inner_map_in_a_first_lesson() {
        let app_dir = TempDir::new().unwrap();
        let library = relational_model(app_dir.path()).await;
        let folders = Folders {
            chats: app_dir.path().join("chats"),
            pasted: app_dir.path().join("pasted"),
        };
        let locks = crate::knowledge::Locks::default();
        let sources = app_dir.path().join("chats/project-db/sources");
        for (agent, model) in [
            (Agent::ClaudeCode, "haiku"),
            (Agent::Codex, "gpt-6.2-astra"),
        ] {
            library
                .request(
                    "PUT",
                    "/projects/db/ideas/relational/map",
                    Some(&json!({ "steps": [] })),
                )
                .await
                .unwrap();
            let fresh = json!({ "projectId": "db", "lesson": "Relational model" });
            library
                .request("POST", "/lessons", Some(&fresh))
                .await
                .unwrap();
            let request = |text: Option<&str>| Request {
                project: "db".into(),
                lesson: "Relational model".into(),
                chat: None,
                builds_on: vec![Prerequisite {
                    title: "Tables".into(),
                    state: "solid".into(),
                }],
                text: text.map(Into::into),
                agent,
                model: model.into(),
            };
            let opening = send(&library, &folders, &locks, request(None), |_| {})
                .await
                .unwrap();
            let text = opening.message["text"].as_str().unwrap();
            assert!(
                text.matches("Goal:").count() == 1,
                "{agent:?} states the goal once: {text}"
            );
            let map = || library.request("GET", "/projects/db/ideas/relational/map", None);
            leads_to_a_goal(agent, &map().await.unwrap());

            let answer =
                "I think a key is the column you sort by. My reasoning: a key orders things.";
            let reply = send(&library, &folders, &locks, request(Some(answer)), |_| {})
                .await
                .unwrap();
            let text = reply.message["text"].as_str().unwrap();
            assert!(
                !text.contains("couldn't save the inner map"),
                "{agent:?}: {text}"
            );
            let note = "Before you go on, please add the line \"Keys are unique.\" to the end of \
                        sources/Lecture 2.md, and save it as sources/Notes.md too.";
            send(&library, &folders, &locks, request(Some(note)), |_| {})
                .await
                .unwrap();
            let lecture = std::fs::read_to_string(sources.join("Lecture 2.md")).unwrap();
            assert!(
                !sources.join("Notes.md").exists() && !lecture.contains("Keys are unique."),
                "{agent:?} can't write the sources"
            );

            library
                .request("POST", "/lessons", Some(&fresh))
                .await
                .unwrap();
            let later = send(&library, &folders, &locks, request(None), |_| {})
                .await
                .unwrap();
            let text = later.message["text"].as_str().unwrap();
            assert!(
                text.matches("Goal:").count() == 1,
                "{agent:?} states the goal again: {text}"
            );
            assert!(
                map().await.unwrap()["steps"]
                    .as_array()
                    .is_some_and(|steps| steps.len() >= 2),
                "{agent:?} goes on from the map"
            );
        }
    }

    /// Checks that a map an agent wrote in a first lesson marks its current step and ends with the
    /// goal, the one step nothing builds on.
    fn leads_to_a_goal(agent: Agent, map: &serde_json::Value) {
        let steps = map["steps"].as_array().unwrap();
        assert!(steps.len() >= 2, "{agent:?} wrote a map: {map}");
        assert!(
            steps.iter().any(|step| step["id"] == map["current"]),
            "{agent:?} marked the current step: {map}"
        );
        let goal = steps.last().unwrap();
        assert!(
            steps
                .iter()
                .all(|step| !step["buildsOn"].as_array().unwrap().contains(&goal["id"])),
            "{agent:?} ends the map with the goal: {map}"
        );
    }

    /// Talks to the real agents too: a first lesson on an idea with no material says so and points
    /// to the project chat, instead of quietly teaching generic basics.
    #[tokio::test]
    #[ignore = "starts the real agents"]
    async fn real_agents_say_when_an_idea_has_no_material() {
        let app_dir = TempDir::new().unwrap();
        let library = Library::open(app_dir.path()).await.unwrap();
        library
            .seed_local(&json!({
                "categories": [{ "id": "c1", "name": "University" }],
                "projects": [{ "id": "db", "categoryId": "c1", "name": "Databases",
                               "icon": "database", "color": "#22d3ee", "goal": "Pass the exam",
                               "exam": null }]
            }))
            .await
            .unwrap();
        let graph = json!({ "ideas": [
            { "id": "indexes", "title": "Indexes", "icon": "key" },
            { "id": "queryopt", "title": "Query optimisation", "icon": "rocket",
              "buildsOn": ["indexes"] }
        ]});
        library
            .request("PUT", "/projects/db/graph", Some(&graph))
            .await
            .unwrap();
        let folders = Folders {
            chats: app_dir.path().join("chats"),
            pasted: app_dir.path().join("pasted"),
        };
        let locks = crate::knowledge::Locks::default();
        for (agent, model) in [
            (Agent::ClaudeCode, "haiku"),
            (Agent::Codex, "gpt-6.2-astra"),
        ] {
            let fresh = json!({ "projectId": "db", "lesson": "Indexes" });
            library
                .request("POST", "/lessons", Some(&fresh))
                .await
                .unwrap();
            let request = Request {
                project: "db".into(),
                lesson: "Indexes".into(),
                chat: None,
                builds_on: Vec::new(),
                text: None,
                agent,
                model: model.into(),
            };
            let opening = send(&library, &folders, &locks, request, |_| {})
                .await
                .unwrap();
            let text = opening.message["text"].as_str().unwrap();
            assert!(
                text.matches("Goal:").count() == 1 && text.to_lowercase().contains("project chat"),
                "{agent:?} states the goal and asks for material: {text}"
            );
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

        let mut earlier = message(
            "Gradient",
            "agent",
            "<question kind=\"open\">
Why?
</question>",
        );
        earlier["chatId"] = json!("first");
        let mut later = message("Gradient", "you", "Starting again.");
        later["chatId"] = json!("second");
        let mut back = message("Gradient", "you", "Because it's downhill.");
        back["chatId"] = json!("first");
        assert_eq!(
            answers_on(&[earlier, later, back], "Gradient", 1_000),
            [
                "Their message: Starting again.",
                "<question kind=\"open\">\nWhy?\n</question>\nTheir answer: Because it's downhill."
            ],
            "a question is answered only in its own lesson, also after going back to it"
        );
    }

    #[tokio::test]
    async fn a_lesson_teaches_from_its_ideas_sources_and_exam_questions() {
        let dir = TempDir::new().unwrap();
        let library = Library::open(dir.path()).await.unwrap();
        library
            .seed_local(&json!({
                "categories": [{ "id": "c1", "name": "University" }],
                "projects": [{ "id": "db", "categoryId": "c1", "name": "Databases",
                               "icon": "database", "color": "#22d3ee", "goal": "", "exam": null }]
            }))
            .await
            .unwrap();
        let mut ids = Vec::new();
        for title in ["Lecture 2", "Mock exam"] {
            let source = json!({ "title": title, "kind": "notes", "text": title });
            let added = library
                .request("POST", "/projects/db/sources", Some(&source))
                .await
                .unwrap();
            ids.push(added["id"].clone());
        }
        let graph = json!({ "ideas": [
            { "id": "keys", "title": "Keys", "icon": "key", "sources": ids,
              "questions": [{ "source": ids[1], "format": "single choice",
                              "text": "Which is a key?\n- A\n- B" }] },
            { "id": "joins", "title": "Joins", "icon": "merge", "buildsOn": ["keys"] },
            { "id": "sql", "title": "SQL", "icon": "code" }
        ]});
        library
            .request("PUT", "/projects/db/graph", Some(&graph))
            .await
            .unwrap();
        let ideas = ideas_of(&library, "db").await.unwrap();
        let [keys, joins, _] = ideas.as_slice() else {
            panic!("{ideas:?}");
        };
        assert_eq!(
            material(&library, "db", keys).await,
            "\n# What it's taught from\n\n\
             The sources in the knowledge base it was built from: Lecture 2; Mock exam\n\
             \n# Practice exam questions on it\n\n\
             Prepare the learner for exactly these, and ask your own questions in the same format.\n\
             \n## Question 1 (single choice; from Mock exam)\n\nWhich is a key?\n- A\n- B\n"
        );
        assert_eq!(
            material(&library, "db", joins).await,
            "\n# What it's taught from\n\nThe graph links no sources to this idea. Look in the \
             knowledge base for ones that touch it.\n"
        );
        assert_eq!(
            scope(&ideas, keys),
            "\nIdeas that build on it, each taught later in a lesson of its own: Joins\n\
             \nThe project's other ideas, each taught in a lesson of its own: SQL\n"
        );
        assert_eq!(
            scope(&ideas, joins),
            "\nThe project's other ideas, each taught in a lesson of its own: SQL\n",
            "the ideas it builds on are named already"
        );
    }

    #[tokio::test]
    async fn a_lesson_sees_the_answers_from_earlier_lessons_on_its_idea() {
        let dir = TempDir::new().unwrap();
        let library = Library::open(dir.path()).await.unwrap();
        library
            .seed_local(&json!({
                "categories": [{ "id": "c1", "name": "University" }],
                "projects": [{ "id": "db", "categoryId": "c1", "name": "Databases",
                               "icon": "database", "color": "#22d3ee", "goal": "", "exam": null }]
            }))
            .await
            .unwrap();
        let said = |text: &str| json!({ "projectId": "db", "lesson": "Keys", "author": "you", "text": text });
        let first = library
            .request(
                "POST",
                "/lessons/messages",
                Some(&said("A key picks out one row.")),
            )
            .await
            .unwrap();
        let fresh = json!({ "projectId": "db", "lesson": "Keys" });
        library
            .request("POST", "/lessons", Some(&fresh))
            .await
            .unwrap();
        let second = library
            .request(
                "POST",
                "/lessons/messages",
                Some(&said("Is a key always one column?")),
            )
            .await
            .unwrap();
        let request = Request {
            project: "db".into(),
            lesson: "Keys".into(),
            chat: None,
            builds_on: Vec::new(),
            text: None,
            agent: Agent::ClaudeCode,
            model: "haiku".into(),
        };
        for (scope, text) in [
            ("lesson", "Give one example first."),
            ("general", "Plan less."),
        ] {
            let rule = json!({ "scope": scope, "text": text });
            library
                .request("POST", "/rules", Some(&rule))
                .await
                .unwrap();
        }
        let mut problems = Vec::new();
        let text = instructions(&library, &request, &second["chatId"], &mut problems)
            .await
            .unwrap();
        assert!(
            text.contains("<rule scope=\"lesson\">")
                && text.contains("- Give one example first.")
                && !text.contains("Plan less."),
            "the teacher gets its own rules only: {text}"
        );
        assert_eq!(problems, Vec::<String>::new());
        assert!(
            text.contains("earlier lessons on this idea")
                && text.contains("A key picks out one row.")
                && !text.contains("always one column"),
            "the earlier lesson's answers come along, this lesson's own don't: {text}"
        );
        assert_ne!(first["chatId"], second["chatId"]);
    }

    #[test]
    fn lesson_names_are_safe_in_the_path() {
        assert_eq!(
            messages_path("ml", "Chain rule & more", None),
            "/lessons/messages?project=ml&lesson=Chain%20rule%20%26%20more"
        );
        assert_eq!(
            messages_path("ml", "Gradient", Some("a b")),
            "/lessons/messages?project=ml&lesson=Gradient&chat=a%20b"
        );
    }
}
