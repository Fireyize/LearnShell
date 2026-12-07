//! The chats: the general one and each project's own. A message is saved first, then the agent
//! answers on this computer, and its answer is saved too, wherever the data lives.
//!
//! Each chat has a folder on this computer that holds the files the learner attached, in `files`,
//! and the text LearnShell pulled out of documents, in `text`. The agent starts there and may read
//! only what's in it.

use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

use chrono::{Local, NaiveDate};
use learnshell_agents::{
    Access, Agent, Cache, Progress, Reply, Turn,
    attachments::{self, Kind},
    usage::Week,
};
use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    graph,
    knowledge::{self, Locks},
    library::{self, Library},
    map, rules,
};

/// What the agents are told, in files the owner can edit. The app text comes after the chat's role.
pub(crate) const APP: &str = include_str!("../prompts/app.md");
const GENERAL: &str = include_str!("../prompts/general.md");
const PROJECT: &str = include_str!("../prompts/project.md");

/// How much of the earlier conversation goes with each message. The oldest part goes first.
const EARLIER_MAX_CHARS: usize = 60_000;

/// What the screens send with a message.
pub struct Message {
    /// `None` for the general chat.
    pub project: Option<String>,
    /// The chat to write in; `None` for the one in use.
    pub chat: Option<String>,
    pub text: String,
    pub agent: Agent,
    pub model: String,
    /// Files to attach, anywhere on this computer.
    pub files: Vec<PathBuf>,
}

/// Where the chats' folders are, and where pasted files wait until they're sent.
pub struct Folders {
    pub chats: PathBuf,
    pub pasted: PathBuf,
}

/// The agent's saved answer, how much of the week's limit it says is used, and how much of the turn
/// came from its cache.
#[derive(Serialize)]
pub struct Sent {
    pub message: Value,
    pub week: Option<Week>,
    pub cache: Option<Cache>,
}

impl Sent {
    pub(crate) async fn save(
        library: &Library,
        path: &str,
        mut message: Value,
        reply: Reply,
    ) -> Result<Self, String> {
        message["author"] = json!("agent");
        message["text"] = json!(reply.text);
        message["tokens"] = json!(reply.tokens);
        let message = library.request("POST", path, Some(&message)).await?;
        Ok(Self {
            message,
            week: reply.week,
            cache: reply.cache,
        })
    }
}

/// Saves `message` with its files, lets the agent answer it, calls `on_progress` with each piece of the
/// answer, and returns the saved answer.
pub async fn send(
    library: &Library,
    folders: &Folders,
    locks: &Locks,
    message: Message,
    on_progress: impl FnMut(Progress),
) -> Result<Sent, String> {
    let earlier = library
        .request(
            "GET",
            &messages_path(message.project.as_deref(), message.chat.as_deref()),
            None,
        )
        .await?;
    let folder = chat_folder(&folders.chats, message.project.as_deref());
    let attached = {
        let folder = folder.clone();
        let files = message.files.clone();
        tauri::async_runtime::spawn_blocking(move || attach(&folder, &files))
            .await
            .map_err(|error| error.to_string())??
    };
    for file in &message.files {
        if file.starts_with(&folders.pasted) {
            let _ = fs::remove_dir_all(file.parent().unwrap_or(file));
        }
    }
    let names: Vec<&str> = attached.iter().map(|(name, _)| name.as_str()).collect();
    let mine = library
        .request(
            "POST",
            "/messages",
            Some(&json!({
                "projectId": message.project, "chatId": message.chat, "author": "you",
                "text": message.text, "files": names
            })),
        )
        .await?;
    let mut problems = Vec::new();
    let instructions = instructions(library, message.project.as_deref(), &mut problems).await?;
    // A project chat's agent may change the knowledge base, so nothing else lays it out meanwhile.
    let lock = message.project.as_deref().map(|project| locks.of(project));
    let _guard = match &lock {
        Some(lock) => Some(lock.lock().await),
        None => None,
    };
    let laid = match message.project.as_deref() {
        Some(project) => Laid::new(library, &folder, project, &mut problems).await,
        None => None,
    };
    let context = notes([
        laid.as_ref().and_then(Laid::note),
        files_note(&folder, &names),
    ]);
    let prompt = prompt(
        earlier.as_array().map_or(&[], Vec::as_slice),
        &message.text,
        context.as_deref(),
    );
    let images: Vec<PathBuf> = attached
        .iter()
        .filter(|(_, kind)| *kind == Kind::Image)
        .map(|(name, _)| folder.join("files").join(name))
        .collect();
    let reply = learnshell_agents::reply(
        &Turn {
            agent: message.agent,
            model: &message.model,
            instructions: &instructions,
            prompt: &prompt,
            folder: &folder,
            images: &images,
            access: if message.project.is_some() {
                Access::Research
            } else {
                Access::Read
            },
        },
        on_progress,
    )
    .await;
    // What the agent changed is taken in even when its answer failed halfway.
    if let (Some(project), Some(laid)) = (message.project.as_deref(), laid) {
        problems.extend(take_back(library, &folder, project, laid).await);
    }
    let mut reply = reply?;
    for problem in problems {
        let _ = write!(reply.text, "\n\n*LearnShell {problem}*");
    }
    // The answer goes to the chat the question went to, even if the learner started another since.
    let answer = json!({
        "projectId": message.project,
        "chatId": mine["chatId"],
        "agent": message.agent,
        "model": message.model,
    });
    Sent::save(library, "/messages", answer, reply).await
}

/// What a project chat's agent finds in its folder to change: the knowledge base, the idea graph
/// and the ideas' inner maps, each as far as the server keeps them.
struct Laid {
    shelf: knowledge::Shelf,
    graph: Option<graph::Laid>,
    maps: Option<map::Laid>,
}

impl Laid {
    /// Lays everything out in `folder`. What a server is too old to give is added to `problems`.
    async fn new(
        library: &Library,
        folder: &Path,
        project: &str,
        problems: &mut Vec<String>,
    ) -> Option<Self> {
        let shelf = given(
            knowledge::lay_out(library, folder, project).await,
            "the knowledge base and the idea graph",
            problems,
        )?;
        let graph = given(
            graph::lay_out(library, folder, project, &shelf).await,
            "the idea graph",
            problems,
        );
        let maps = match graph {
            Some(_) => given(
                map::lay_out(library, folder, project).await,
                "the ideas' inner maps",
                problems,
            ),
            None => None,
        };
        Some(Self { shelf, graph, maps })
    }

    fn note(&self) -> Option<String> {
        notes([
            Some(knowledge::note(&self.shelf, true)),
            self.graph.as_ref().map(|_| graph::note()),
            self.maps.as_ref().map(map::note),
        ])
    }
}

/// Takes the agent's changes to the knowledge base, the idea graph and the inner maps back, and
/// returns what went wrong, for the learner to read.
async fn take_back(library: &Library, folder: &Path, project: &str, laid: Laid) -> Vec<String> {
    let ids = match knowledge::take_back(library, folder, project, laid.shelf).await {
        Ok(ids) => ids,
        Err(error) => {
            return vec![format!(
                "couldn't save the changes to the knowledge base or the idea graph: {error}"
            )];
        }
    };
    let mut problems = match laid.graph {
        Some(graph) => match graph::take_back(library, folder, project, graph, &ids).await {
            Ok(unknown) if unknown.is_empty() => Vec::new(),
            Ok(unknown) => vec![format!(
                "left out sources the idea graph named that aren't in the knowledge base: {}",
                unknown.join(", ")
            )],
            Err(error) => vec![format!("couldn't save the idea graph: {error}")],
        },
        None => Vec::new(),
    };
    // After the graph, which may have added the ideas a new map belongs to.
    if let Some(maps) = laid.maps {
        problems.extend(map::take_back(library, folder, project, maps).await);
    }
    problems
}

/// What was laid out for the agent, or `None`. When the server is too old to give `what`, the
/// learner is told so with the answer.
pub(crate) fn given<T>(
    laid: Result<T, String>,
    what: &str,
    problems: &mut Vec<String>,
) -> Option<T> {
    laid.map_err(|error| {
        if library::too_old(&error) {
            problems.push(format!("couldn't give the agent {what}: {error}"));
        }
    })
    .ok()
}

/// A file an agent wrote, without the byte order mark Windows PowerShell writes first, which JSON
/// doesn't allow. `None` when there's no such file.
pub(crate) fn written_by_agent(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    Some(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text,
    })
}

/// One chat's own folder. It's made when the chat gets its first message.
pub(crate) fn chat_folder(chats: &Path, project: Option<&str>) -> PathBuf {
    chats.join(match project {
        Some(id) => format!("project-{}", encoded(id)),
        None => "general".into(),
    })
}

/// Where a picture attached to a chat is, if `name` is one of the chat's files and still there.
pub fn attached_image(chats: &Path, project: Option<&str>, name: &str) -> Option<PathBuf> {
    let path = chat_folder(chats, project).join("files").join(name);
    let plain = Path::new(name).file_name() == Some(name.as_ref());
    (plain && attachments::is_image(&path) && path.is_file()).then_some(path)
}

/// Checks a dropped or pasted file, for the screens to show before it's sent.
pub fn check(path: &Path) -> Result<(), String> {
    attachments::check(path).map(|_| ())
}

/// A pasted file's name, decoded from the percent-encoding it travels in, with anything a file
/// name can't hold replaced.
pub fn safe_file_name(encoded: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = encoded.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        let hex = tail.get(..2).and_then(|hex| std::str::from_utf8(hex).ok());
        match hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            Some(decoded) if byte == b'%' => {
                bytes.push(decoded);
                rest = &tail[2..];
            }
            _ => {
                bytes.push(byte);
                rest = tail;
            }
        }
    }
    String::from_utf8_lossy(&bytes)
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect::<String>()
        .trim_matches([' ', '.'])
        .to_owned()
}

/// Copies `files` into the chat's folder, with a text version of each document, and returns the
/// names they got there. Nothing is copied unless every file can be attached.
fn attach(folder: &Path, files: &[PathBuf]) -> Result<Vec<(String, Kind)>, String> {
    let name_of = |path: &Path| {
        path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    };
    let kinds = files
        .iter()
        .map(|path| attachments::check(path).map_err(|error| format!("{}: {error}", name_of(path))))
        .collect::<Result<Vec<_>, _>>()?;
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let (originals, texts) = (folder.join("files"), folder.join("text"));
    for dir in [&originals, &texts] {
        fs::create_dir_all(dir).map_err(|error| format!("couldn't attach the files: {error}"))?;
    }
    let mut attached = Vec::new();
    for (path, kind) in files.iter().zip(kinds) {
        let name = free_name(&originals, &name_of(path));
        let copy = originals.join(&name);
        fs::copy(path, &copy)
            .map_err(|error| format!("{}: couldn't copy it: {error}", name_of(path)))?;
        match attachments::text_version(&copy, kind) {
            Ok(Some(text)) => {
                fs::write(texts.join(format!("{name}.txt")), text)
                    .map_err(|error| format!("{name}: couldn't save its text: {error}"))?;
            }
            Ok(None) => {}
            // The agent can still open a PDF itself.
            Err(_) if kind == Kind::Pdf => {}
            Err(error) => {
                let _ = fs::remove_file(&copy);
                return Err(format!("{name}: {error}"));
            }
        }
        attached.push((name, kind));
    }
    Ok(attached)
}

/// `name`, or `name (2)` and so on if the folder has a file by that name already.
pub(crate) fn free_name(folder: &Path, name: &str) -> String {
    if !folder.join(name).exists() {
        return name.to_owned();
    }
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, format!(".{extension}")),
        _ => (name, String::new()),
    };
    (2..=u32::MAX)
        .map(|n| format!("{stem} ({n}){extension}"))
        .find(|candidate| !folder.join(candidate).exists())
        .unwrap_or_else(|| name.to_owned())
}

/// Tells the agent which files the chat has, and which came with the new message.
pub(crate) fn files_note(folder: &Path, new: &[&str]) -> Option<String> {
    let mut names: Vec<String> = fs::read_dir(folder.join("files"))
        .ok()?
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    if names.is_empty() {
        return None;
    }
    names.sort();
    let mut note = String::from(
        "<files_in_this_chat>\nThe learner attached these files to this chat. They're in your \
         working folder; open them when they help. For documents, LearnShell also wrote out their \
         text, which is quicker to read.\n",
    );
    for name in names {
        let _ = write!(note, "\n- files/{name}");
        if folder.join("text").join(format!("{name}.txt")).exists() {
            let _ = write!(note, " (text: text/{name}.txt)");
        }
        if new.contains(&name.as_str()) {
            note.push_str(" (came with the new message)");
        }
    }
    note.push_str("\n</files_in_this_chat>");
    Some(note)
}

/// The notes that go before the new message, each on its own, if there are any.
pub(crate) fn notes<const N: usize>(notes: [Option<String>; N]) -> Option<String> {
    let notes: Vec<String> = notes.into_iter().flatten().collect();
    (!notes.is_empty()).then(|| {
        notes.join(
            "

",
        )
    })
}

/// Where one chat's messages are read: `chat`, or the one in use.
pub fn messages_path(project: Option<&str>, chat: Option<&str>) -> String {
    let mut query = Vec::new();
    if let Some(id) = project {
        query.push(format!("project={}", encoded(id)));
    }
    if let Some(id) = chat {
        query.push(format!("chat={}", encoded(id)));
    }
    if query.is_empty() {
        "/messages".into()
    } else {
        format!("/messages?{}", query.join("&"))
    }
}

/// Where a project's chats, or the general chat's, are listed.
pub fn chats_path(project: Option<&str>) -> String {
    match project {
        Some(id) => format!("/chats?project={}", encoded(id)),
        None => "/chats".into(),
    }
}

/// The chat's role, how LearnShell works, the learner's rules, today's date and the learner's
/// projects.
async fn instructions(
    library: &Library,
    project: Option<&str>,
    problems: &mut Vec<String>,
) -> Result<String, String> {
    let categories = library.request("GET", "/categories", None).await?;
    let projects = library.request("GET", "/projects", None).await?;
    let today = Local::now().date_naive();
    let mut text = String::new();
    match project {
        None => {
            text.push_str(GENERAL);
            text.push('\n');
            text.push_str(APP);
            text.push_str(&rules::section(library, "general", problems).await);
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
            text.push_str(&rules::section(library, "project", problems).await);
            let _ = write!(text, "\n# Today\n\n{}\n", today.format("%A, %-d %B %Y"));
            let _ = write!(text, "\n# This project\n\n{}\n", describe(project, today));
        }
    }
    Ok(text)
}

/// One line about a project: its name, goal and exam.
pub(crate) fn describe(project: &Value, today: NaiveDate) -> String {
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

/// The earlier conversation, as much as fits, the chat's files, then the new message.
pub(crate) fn prompt(earlier: &[Value], text: &str, files: Option<&str>) -> String {
    let mut kept = Vec::new();
    let mut size = 0;
    for message in earlier.iter().rev() {
        let who = if message["author"] == "you" {
            "Learner"
        } else {
            "You"
        };
        let mut entry = format!("{who}: {}", message["text"].as_str().unwrap_or(""));
        let attached: Vec<&str> = message["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if !attached.is_empty() {
            let _ = write!(entry, "\n[Attached: {}]", attached.join(", "));
        }
        size += entry.len();
        if size > EARLIER_MAX_CHARS {
            break;
        }
        kept.push(entry);
    }
    let text = if text.trim().is_empty() {
        "(The learner sent the files without a message.)"
    } else {
        text
    };
    if kept.is_empty() && files.is_none() {
        return text.to_owned();
    }
    kept.reverse();
    let mut prompt = String::new();
    if !kept.is_empty() {
        let _ = write!(
            prompt,
            "<earlier_in_this_chat>\n{}\n</earlier_in_this_chat>\n\n",
            kept.join("\n\n")
        );
    }
    if let Some(files) = files {
        let _ = write!(prompt, "{files}\n\n");
    }
    let _ = write!(prompt, "The learner's new message:\n\n{text}");
    prompt
}

/// Makes a project id safe to put in a query string.
pub(crate) fn encoded(text: &str) -> String {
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

    use super::{
        Folders, Message, attach, attached_image, describe, files_note, given, instructions,
        messages_path, prompt, safe_file_name, send,
    };
    use crate::library::Library;

    #[tokio::test]
    async fn each_chat_gets_its_own_rules_and_the_ones_for_every_agent() {
        let app_dir = TempDir::new().unwrap();
        let library = Library::open(app_dir.path()).await.unwrap();
        library
            .seed_local(&json!({
                "categories": [{ "id": "c1", "name": "University" }],
                "projects": [{ "id": "ml", "categoryId": "c1", "name": "ML Engineering",
                               "icon": "brain", "color": "#60a5fa", "goal": "", "exam": null }]
            }))
            .await
            .unwrap();
        for scope in ["all", "general", "project", "lesson"] {
            let rule = json!({ "scope": scope, "text": format!("Rule for {scope}.") });
            library
                .request("POST", "/rules", Some(&rule))
                .await
                .unwrap();
        }
        for (project, own, others) in [
            (None, "general", ["project", "lesson"]),
            (Some("ml"), "project", ["general", "lesson"]),
        ] {
            let mut problems = Vec::new();
            let text = instructions(&library, project, &mut problems)
                .await
                .unwrap();
            assert!(text.contains("- Rule for all."), "{text}");
            assert!(text.contains(&format!("- Rule for {own}.")), "{text}");
            assert!(text.contains(&format!("<rule scope=\"{own}\">")), "{text}");
            for other in others {
                assert!(!text.contains(&format!("Rule for {other}.")), "{text}");
            }
            assert!(
                text.find("Standing rules") < text.find("# Today"),
                "the rules come right after the prompt"
            );
            assert_eq!(problems, Vec::<String>::new());
        }
    }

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
        let folders = Folders {
            chats: app_dir.path().join("chats"),
            pasted: app_dir.path().join("pasted"),
        };
        let word = app_dir.path().join("word.md");
        std::fs::write(&word, "The word is MANGO.").unwrap();
        for (agent, model) in [
            (Agent::ClaudeCode, "haiku"),
            (Agent::Codex, "gpt-6.2-astra"),
        ] {
            let mut pieces = 0;
            let answer = send(
                &library,
                &folders,
                &crate::knowledge::Locks::default(),
                Message {
                    project: Some("ml".into()),
                    chat: None,
                    text: format!(
                        "Which project is this chat in, and what is the word in the attached \
                         file? Answer with the name and the word only. Also add a source to the \
                         knowledge base titled `Fruit {model}` whose whole text is that word."
                    ),
                    agent,
                    model: model.into(),
                    files: vec![word.clone()],
                },
                |_| pieces += 1,
            )
            .await
            .unwrap();
            assert!(pieces > 0, "{agent:?} sent its answer");
            assert!(
                answer.message["tokens"].as_u64().unwrap() > 0,
                "{agent:?} said what it cost"
            );
            let text = answer.message["text"].as_str().unwrap();
            assert!(
                text.contains("ML Engineering") && text.contains("MANGO"),
                "{agent:?} knew the project and read the file: {}",
                answer.message
            );
        }
        let chat = library
            .request("GET", "/messages?project=ml", None)
            .await
            .unwrap();
        assert_eq!(chat.as_array().unwrap().len(), 4);
        assert_eq!(chat[1]["model"], "haiku");
        let sources = library
            .request("GET", "/projects/ml/sources/texts", None)
            .await
            .unwrap();
        let titles: Vec<&str> = sources
            .as_array()
            .unwrap()
            .iter()
            .map(|source| source["title"].as_str().unwrap())
            .collect();
        assert_eq!(
            titles,
            ["Fruit haiku", "Fruit gpt-6.2-astra"],
            "both agents added a source"
        );
        assert!(sources[0]["text"].as_str().unwrap().contains("MANGO"));
    }

    /// Talks to the real agents, like the test above: each builds a graph from two lectures, then
    /// reworks it for a practice exam.
    #[tokio::test]
    #[ignore = "starts the real agents"]
    async fn real_agents_build_the_graph_and_work_in_a_practice_exam() {
        let app_dir = TempDir::new().unwrap();
        let library = Library::open(app_dir.path()).await.unwrap();
        let project = |id: &str| {
            json!({ "id": id, "categoryId": "c1", "name": "Analysis", "icon": "function",
                    "color": "#60a5fa", "goal": "Pass the exam", "exam": null })
        };
        library
            .seed_local(&json!({
                "categories": [{ "id": "c1", "name": "University" }],
                "projects": [project("claude"), project("codex")]
            }))
            .await
            .unwrap();
        let folders = Folders {
            chats: app_dir.path().join("chats"),
            pasted: app_dir.path().join("pasted"),
        };
        let locks = crate::knowledge::Locks::default();
        for (agent, model, id) in [
            (Agent::ClaudeCode, "haiku", "claude"),
            (Agent::Codex, "gpt-6.2-astra", "codex"),
        ] {
            build_then_work_in_an_exam(&library, &folders, &locks, agent, model, id).await;
        }
    }

    /// One agent builds a project's graph from two lectures, then works in a practice exam.
    async fn build_then_work_in_an_exam(
        library: &Library,
        folders: &Folders,
        locks: &crate::knowledge::Locks,
        agent: Agent,
        model: &str,
        id: &str,
    ) {
        let sources = format!("/projects/{id}/sources");
        let add =
            |title: &str, text: &str| json!({ "title": title, "kind": "notes", "text": text });
        for source in [
            add(
                "Lecture 1 Derivatives",
                "The derivative f'(x) is the slope of f at x: the limit of (f(x+h)-f(x))/h. \
                 Power rule: (x^n)' = n x^(n-1). (sin x)' = cos x.",
            ),
            add(
                "Lecture 2 Chain rule",
                "The chain rule differentiates a function inside a function: \
                 (f(g(x)))' = f'(g(x)) g'(x). It needs derivatives first.",
            ),
        ] {
            library
                .request("POST", &sources, Some(&source))
                .await
                .unwrap();
        }
        let say = |text: &str| Message {
            project: Some(id.into()),
            chat: None,
            text: text.into(),
            agent,
            model: model.into(),
            files: Vec::new(),
        };
        let graph_path = crate::graph::graph_path(id);
        send(
            library,
            folders,
            locks,
            say("Build the idea graph from the sources."),
            |_| {},
        )
        .await
        .unwrap();
        let graph = library.request("GET", &graph_path, None).await.unwrap();
        let ideas = graph["ideas"].as_array().unwrap();
        assert!(ideas.len() >= 2, "{agent:?} built a graph: {graph}");
        assert!(
            ideas
                .iter()
                .all(|idea| !idea["sources"].as_array().unwrap().is_empty()),
            "{agent:?} linked every idea to its sources: {graph}"
        );
        assert!(
            ideas
                .iter()
                .any(|idea| !idea["buildsOn"].as_array().unwrap().is_empty()),
            "{agent:?} linked ideas that build on others: {graph}"
        );

        let exam = add(
            "Practice exam 2025",
            "Each question has exactly one right answer.\n\n\
             1. What is the derivative of sin(x^2)?\n(a) cos(x^2) (b) 2x cos(x^2) (c) 2x sin(x^2)\n\n\
             2. What is the derivative of x^3?\n(a) 3x^2 (b) x^2 (c) 3x^3",
        );
        let exam = library
            .request("POST", &sources, Some(&exam))
            .await
            .unwrap();
        send(
            library,
            folders,
            locks,
            say("I added a practice exam. Work it into the graph."),
            |_| {},
        )
        .await
        .unwrap();
        let graph = library.request("GET", &graph_path, None).await.unwrap();
        let questions: Vec<&serde_json::Value> = graph["ideas"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|idea| idea["questions"].as_array().unwrap())
            .collect();
        assert!(
            questions.len() >= 2
                && questions.iter().all(|question| {
                    question["source"] == exam["id"]
                        && question["format"].as_str().unwrap().contains("choice")
                }),
            "{agent:?} attached the exam's questions with their format: {graph}"
        );
        assert!(
            graph["ideas"]
                .as_array()
                .unwrap()
                .iter()
                .any(|idea| { idea["sources"].as_array().unwrap().contains(&exam["id"]) }),
            "{agent:?} linked the exam to the ideas it tests: {graph}"
        );
    }

    #[test]
    fn the_first_message_goes_alone_and_later_ones_bring_the_chat_along() {
        assert_eq!(prompt(&[], "Hi", None), "Hi");
        let earlier = [
            json!({ "author": "you", "text": "What is a gradient?" }),
            json!({ "author": "agent", "text": "The direction of steepest ascent." }),
        ];
        assert_eq!(
            prompt(&earlier, "Why steepest?", None),
            "<earlier_in_this_chat>\nLearner: What is a gradient?\n\n\
             You: The direction of steepest ascent.\n</earlier_in_this_chat>\n\n\
             The learner's new message:\n\nWhy steepest?"
        );
    }

    #[test]
    fn attached_files_are_copied_once_each_and_the_agent_hears_of_them() {
        let dir = TempDir::new().unwrap();
        let chat = dir.path().join("chat");
        let notes = dir.path().join("notes.md");
        std::fs::write(&notes, "# Gradients").unwrap();
        let broken = dir.path().join("lecture.docx");
        std::fs::write(&broken, "not a zip").unwrap();

        assert!(attach(&chat, &[notes.clone(), dir.path().join("gone.png")]).is_err());
        assert!(
            !chat.exists(),
            "nothing is copied unless every file can be attached"
        );
        assert!(
            attach(&chat, &[broken])
                .unwrap_err()
                .starts_with("lecture.docx: ")
        );

        let first = attach(&chat, std::slice::from_ref(&notes)).unwrap();
        let second = attach(&chat, &[notes]).unwrap();
        assert_eq!(first[0].0, "notes.md");
        assert_eq!(second[0].0, "notes (2).md");
        let note = files_note(&chat, &["notes (2).md"]).unwrap();
        assert!(note.contains("\n- files/notes (2).md (came with the new message)\n"));
        assert!(note.contains("\n- files/notes.md\n"));
        assert_eq!(files_note(&dir.path().join("empty"), &[]), None);

        let earlier = [json!({ "author": "you", "text": "Look", "files": ["notes.md"] })];
        let text = prompt(&earlier, "", Some("<files_in_this_chat/>"));
        assert_eq!(
            text,
            "<earlier_in_this_chat>\nLearner: Look\n[Attached: notes.md]\n</earlier_in_this_chat>\n\n\
             <files_in_this_chat/>\n\n\
             The learner's new message:\n\n(The learner sent the files without a message.)"
        );
    }

    #[test]
    fn a_server_too_old_for_what_the_agent_needs_is_named_with_the_answer() {
        let too_old = "the server doesn't know this yet. Update it to the newest version";
        let mut problems = Vec::new();
        assert_eq!(
            given::<()>(Err(too_old.into()), "the idea graph", &mut problems),
            None
        );
        assert_eq!(
            given::<()>(
                Err("can't reach the server".into()),
                "the idea graph",
                &mut problems
            ),
            None
        );
        assert_eq!(given(Ok(1), "the idea graph", &mut problems), Some(1));
        assert_eq!(
            problems,
            [format!("couldn't give the agent the idea graph: {too_old}")]
        );
    }

    #[test]
    fn only_a_chats_own_pictures_are_found() {
        let dir = TempDir::new().unwrap();
        let files = dir.path().join("project-ml").join("files");
        std::fs::create_dir_all(&files).unwrap();
        for name in ["shot.PNG", "notes.md"] {
            std::fs::write(files.join(name), "x").unwrap();
        }
        std::fs::write(dir.path().join("outside.png"), "x").unwrap();
        let found = |project, name| attached_image(dir.path(), project, name);
        assert_eq!(found(Some("ml"), "shot.PNG"), Some(files.join("shot.PNG")));
        assert_eq!(found(Some("ml"), "notes.md"), None, "not a picture");
        assert_eq!(found(Some("ml"), "gone.png"), None, "deleted");
        assert_eq!(found(None, "shot.PNG"), None, "another chat's");
        assert_eq!(found(Some("ml"), "../../outside.png"), None);
        assert_eq!(found(Some("ml"), "..\\..\\outside.png"), None);
    }

    #[test]
    fn a_long_chat_keeps_its_newest_part() {
        let old = json!({ "author": "you", "text": "x".repeat(70_000) });
        let new = json!({ "author": "agent", "text": "recent" });
        let text = prompt(&[old, new], "Hi", None);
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
    fn pasted_names_are_decoded_and_safe() {
        assert_eq!(
            safe_file_name("Bildschirmfoto%20%C3%BCber.png"),
            "Bildschirmfoto über.png"
        );
        assert_eq!(safe_file_name("..%2F..%5Csecret%3F.txt"), "_.._secret_.txt");
        assert_eq!(safe_file_name("100%"), "100%");
    }

    #[test]
    fn project_ids_are_safe_in_the_path() {
        assert_eq!(messages_path(None, None), "/messages");
        assert_eq!(messages_path(Some("ml"), None), "/messages?project=ml");
        assert_eq!(messages_path(None, Some("c1")), "/messages?chat=c1");
        assert_eq!(
            messages_path(Some("a b&c"), Some("c1")),
            "/messages?project=a%20b%26c&chat=c1"
        );
    }
}
