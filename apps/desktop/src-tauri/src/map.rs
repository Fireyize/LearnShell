//! Each idea's inner map: the small steps the idea is made of, from what the learner already knows
//! up to the idea, each building on the steps it needs first.
//!
//! A lesson's agent gets its idea's map with the message and changes it by writing
//! `inner-map.json` in a folder of its own that holds nothing else, so it can't touch the sources.
//! The project chat's agent finds every idea's map in `maps/` in its folder and may change them
//! when the learner asks. LearnShell takes the files back once the agent is done.

use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use serde_json::{Value, json};

use crate::{chat, library::Library};

/// What a lesson's agent writes to change its idea's map.
pub const LESSON_FILE: &str = "inner-map.json";

/// Where the project chat's agent finds the maps.
const MAPS_DIR: &str = "maps";

/// How a map is written, for the agents.
const SHAPE: &str = "{ \"current\": \"primary-key\", \"steps\": [\n  { \"id\": \"rows\", \"title\": \
                     \"A table holds rows\", \"state\": \"solid\", \"buildsOn\": [] },\n  { \"id\": \
                     \"primary-key\", \"title\": \"A primary key picks out one row\", \"state\": \
                     \"new\", \"buildsOn\": [\"rows\"] },\n  { \"id\": \"goal\", \"title\": \
                     \"Pick a primary key for a table\", \"state\": \"new\", \"buildsOn\": \
                     [\"primary-key\"] }\n] }";

/// What each field means, for the agents.
const FIELDS: &str = "- `id`: short, lowercase, unique in the map. Keep the ids of steps that stay.\n\
                      - `title`: the step in a few words, as one small fact or concept.\n\
                      - `state`: `new`, `fading` or `solid`: how well the learner holds the step, \
                      judged only from their own answers and reasoning, never from how sure they \
                      say they are.\n\
                      - `buildsOn`: the ids of the steps this one needs first.\n\
                      - `current`: the id of the step being taught now.\n\
                      The steps go in the order they're taught. The last one is the goal: what \
                      the learner can do once the idea is learned, and the only step nothing \
                      builds on.";

/// Where one idea's map is read and written.
pub fn map_path(project: &str, idea: &str) -> String {
    format!(
        "/projects/{}/ideas/{}/map",
        chat::encoded(project),
        chat::encoded(idea)
    )
}

/// Where the maps of a project's ideas are listed.
pub fn maps_path(project: &str) -> String {
    format!("/projects/{}/maps", chat::encoded(project))
}

/// A map as the agents read and write it, without the project and idea it belongs to.
fn shown(map: &Value) -> Value {
    json!({ "current": map["current"], "steps": map["steps"] })
}

/// A folder of a lesson's own for one turn, holding only the map it may write. It's removed again
/// when dropped.
pub struct Scratch {
    pub folder: PathBuf,
}

impl Scratch {
    pub fn new() -> Result<Self, String> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder =
            std::env::temp_dir().join(format!("learnshell-map-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder)
            .map_err(|error| format!("couldn't prepare the inner map: {error}"))?;
        Ok(Self { folder })
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// Tells a lesson's agent its idea's map, how to change it, and where the project's files are, since
/// it starts in a folder of its own.
pub fn lesson_note(map: &Value, project_folder: &Path) -> String {
    let mut note = String::from(
        "<inner_map>\nThis idea's inner map: the small steps it's made of, from what the learner \
         already knows up to the idea itself.\n\n",
    );
    if map["steps"].as_array().is_none_or(Vec::is_empty) {
        note.push_str("It has no map yet: write it in your first message, before you teach.\n");
    } else {
        let _ = writeln!(note, "{}", shown(map));
    }
    let _ = write!(
        note,
        "\nTo change the map, write the whole new map to `{LESSON_FILE}` in your working folder, \
         in this shape:\n\n{SHAPE}\n\n{FIELDS}\n\nLearnShell saves it when you're done. Your \
         working folder holds nothing else: the project's files named here (`sources/`, \
         `originals/`, `files/`, `text/`) are in `{}`. Read them there.\n</inner_map>",
        project_folder.display()
    );
    note
}

/// Saves the map a lesson's agent wrote in `scratch`, if it wrote one.
pub async fn take_back_lesson(
    library: &Library,
    scratch: &Path,
    project: &str,
    idea: &str,
) -> Result<(), String> {
    let Some(text) = chat::written_by_agent(&scratch.join(LESSON_FILE)) else {
        return Ok(());
    };
    let map: Value = serde_json::from_str(&text)
        .map_err(|error| format!("{LESSON_FILE} isn't valid: {error}"))?;
    library
        .request("PUT", &map_path(project, idea), Some(&map))
        .await?;
    Ok(())
}

/// The maps as laid out for the project chat's agent: each file with its text, to see afterwards
/// which ones it changed.
pub struct Laid {
    files: Vec<(String, String)>,
}

/// Writes each idea's map to `maps/<idea id>.json` in the project chat's folder. An error on a
/// server from before maps were stored; then the agent gets no maps.
pub async fn lay_out(library: &Library, folder: &Path, project: &str) -> Result<Laid, String> {
    let dir = folder.join(MAPS_DIR);
    let _ = fs::remove_dir_all(&dir);
    let maps = library.request("GET", &maps_path(project), None).await?;
    let written = |error: std::io::Error| format!("couldn't lay out the inner maps: {error}");
    fs::create_dir_all(&dir).map_err(written)?;
    let mut files = Vec::new();
    for map in maps.as_array().into_iter().flatten() {
        let file = format!(
            "{}.json",
            chat::safe_file_name(map["ideaId"].as_str().unwrap_or_default())
        );
        let text = serde_json::to_string_pretty(&shown(map)).map_err(|error| error.to_string())?;
        fs::write(dir.join(&file), &text).map_err(written)?;
        files.push((file, text));
    }
    Ok(Laid { files })
}

/// Tells the project chat's agent where the maps are and how they're written.
pub fn note(laid: &Laid) -> String {
    let names: Vec<&str> = laid.files.iter().map(|(file, _)| file.as_str()).collect();
    let have = if names.is_empty() {
        "No idea has one yet.".to_owned()
    } else {
        format!("The ideas that have one: {}.", names.join(", "))
    };
    format!(
        "<inner_maps>\nEach idea of the graph can have an inner map: the small steps it's made of, \
         from what the learner already knows up to the idea. Lessons build and adjust them from the \
         learner's answers. They're in `{MAPS_DIR}/`, one file per idea, named by the idea's id. \
         {have} Open one only when the learner asks about it. To change one, or make one, write \
         `{MAPS_DIR}/<idea id>.json` in this shape:\n\n{SHAPE}\n\n{FIELDS}\n\nLearnShell takes it in \
         when you're done.\n</inner_maps>"
    )
}

/// Takes the maps the project chat's agent changed or made back, and returns what went wrong.
pub async fn take_back(library: &Library, folder: &Path, project: &str, laid: Laid) -> Vec<String> {
    let Ok(entries) = fs::read_dir(folder.join(MAPS_DIR)) else {
        return Vec::new();
    };
    let mut problems = Vec::new();
    for path in entries.flatten().map(|entry| entry.path()) {
        let (Some(idea), Some("json")) = (
            path.file_stem().and_then(|stem| stem.to_str()),
            path.extension().and_then(|extension| extension.to_str()),
        ) else {
            continue;
        };
        let Some(text) = chat::written_by_agent(&path) else {
            continue;
        };
        let file = format!("{idea}.json");
        if laid.files.contains(&(file, text.clone())) {
            continue;
        }
        let saved = match serde_json::from_str::<Value>(&text) {
            Ok(map) => library
                .request("PUT", &map_path(project, idea), Some(&map))
                .await
                .map(|_| ()),
            Err(error) => Err(format!("it isn't valid: {error}")),
        };
        if let Err(error) = saved {
            problems.push(format!("couldn't save the inner map of {idea}: {error}"));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tempfile::TempDir;

    use super::{Scratch, lay_out, lesson_note, take_back, take_back_lesson};
    use crate::library::Library;

    async fn library_with_keys(dir: &TempDir) -> Library {
        let library = Library::open(dir.path()).await.unwrap();
        library
            .seed_local(&json!({
                "categories": [{ "id": "c1", "name": "University" }],
                "projects": [{ "id": "db", "categoryId": "c1", "name": "Databases",
                               "icon": "database", "color": "#22d3ee", "goal": "", "exam": null }]
            }))
            .await
            .unwrap();
        let graph = json!({ "ideas": [
            { "id": "keys", "title": "Keys", "icon": "key" },
            { "id": "joins", "title": "Joins", "icon": "merge" }
        ]});
        library
            .request("PUT", "/projects/db/graph", Some(&graph))
            .await
            .unwrap();
        library
    }

    #[tokio::test]
    async fn a_lessons_map_comes_back_from_its_own_folder() {
        let dir = TempDir::new().unwrap();
        let library = library_with_keys(&dir).await;
        let empty = library
            .request("GET", "/projects/db/ideas/keys/map", None)
            .await
            .unwrap();
        let note = lesson_note(&empty, dir.path());
        assert!(note.contains("It has no map yet"), "{note}");
        assert!(note.contains(&dir.path().display().to_string()), "{note}");

        let scratch = Scratch::new().unwrap();
        take_back_lesson(&library, &scratch.folder, "db", "keys")
            .await
            .unwrap();
        std::fs::write(
            scratch.folder.join("inner-map.json"),
            // As Windows PowerShell writes it, with a byte order mark.
            concat!(
                "\u{feff}",
                r#"{ "current": "pk", "steps": [
                { "id": "rows", "title": "A table holds rows", "state": "solid" },
                { "id": "pk", "title": "A primary key", "buildsOn": ["rows"] }
            ] }"#
            ),
        )
        .unwrap();
        take_back_lesson(&library, &scratch.folder, "db", "keys")
            .await
            .unwrap();
        let map = library
            .request("GET", "/projects/db/ideas/keys/map", None)
            .await
            .unwrap();
        assert_eq!(map["current"], "pk");
        assert_eq!(map["steps"][0]["state"], "solid");
        assert!(lesson_note(&map, dir.path()).contains(r#""current":"pk""#));

        std::fs::write(scratch.folder.join("inner-map.json"), "{ broken").unwrap();
        assert!(
            take_back_lesson(&library, &scratch.folder, "db", "keys")
                .await
                .is_err()
        );
        let folder = scratch.folder.clone();
        drop(scratch);
        assert!(!folder.exists(), "the lesson's folder goes after the turn");
    }

    #[tokio::test]
    async fn the_project_chat_changes_and_makes_maps_in_its_folder() {
        let dir = TempDir::new().unwrap();
        let library = library_with_keys(&dir).await;
        let map = json!({ "steps": [{ "id": "rows", "title": "A table holds rows" }] });
        library
            .request("PUT", "/projects/db/ideas/keys/map", Some(&map))
            .await
            .unwrap();

        let folder = dir.path().join("agent");
        let laid = lay_out(&library, &folder, "db").await.unwrap();
        assert!(super::note(&laid).contains("keys.json"));
        let maps = folder.join("maps");
        let keys = std::fs::read_to_string(maps.join("keys.json")).unwrap();
        assert!(keys.contains("A table holds rows"));

        std::fs::write(
            maps.join("joins.json"),
            r#"{ "steps": [{ "id": "match", "title": "Rows match on a key" }] }"#,
        )
        .unwrap();
        std::fs::write(maps.join("nope.json"), r#"{ "steps": [] }"#).unwrap();
        let problems = take_back(&library, &folder, "db", laid).await;
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("nope"));
        let joins = library
            .request("GET", "/projects/db/ideas/joins/map", None)
            .await
            .unwrap();
        assert_eq!(joins["steps"][0]["id"], "match");
        let kept = library
            .request("GET", "/projects/db/ideas/keys/map", None)
            .await
            .unwrap();
        assert_eq!(kept["steps"][0]["state"], "new", "untouched, it stays");
    }
}
