//! A project's idea graph, laid out for the project chat's agent as `graph.json` in its folder,
//! next to the sources. The agent builds and reshapes the graph there: its ideas, what each builds
//! on, the sources each was built from, and the practice exam questions on each. LearnShell takes
//! the file back into the graph once the agent is done.

use std::{collections::HashMap, fs, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{chat, knowledge::Shelf, library::Library};

/// Where the graph is laid out for the agent.
const GRAPH_FILE: &str = "graph.json";

/// Icons the app shows for ideas. Another name shows as a sparkle.
const ICONS: &str = "brain, sigma, chart, database, cpu, code, function, vector, loss, chain, \
                     compass, network, mountain, gauge, rocket, shuffle, rewind, robot, grid, \
                     axes, scale, sparkle, dice, layers, percent, target, table, merge, key, \
                     boxes, repeat, timer, lock, handshake, hourglass, bolt";

/// The graph as the agent reads and writes it: sources are named by their file in `sources/`.
#[derive(Serialize, Deserialize)]
struct File {
    ideas: Vec<Idea>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Idea {
    id: String,
    title: String,
    #[serde(default = "sparkle")]
    icon: String,
    #[serde(default)]
    builds_on: Vec<String>,
    #[serde(default)]
    sources: Vec<String>,
    #[serde(default)]
    questions: Vec<Question>,
}

#[derive(Serialize, Deserialize)]
struct Question {
    #[serde(default)]
    source: Option<String>,
    format: String,
    text: String,
}

fn sparkle() -> String {
    "sparkle".into()
}

/// The graph as laid out, to see afterwards whether the agent changed it.
pub struct Laid {
    text: String,
    current: Option<String>,
}

/// Where a project's graph is read and written.
pub fn graph_path(project: &str) -> String {
    format!("/projects/{}/graph", chat::encoded(project))
}

/// Writes the project's graph into its folder, its sources named as `shelf` laid them out. An error
/// on a server from before ideas kept their sources; then the agent gets no graph to change.
pub async fn lay_out(
    library: &Library,
    folder: &Path,
    project: &str,
    shelf: &Shelf,
) -> Result<Laid, String> {
    let file = folder.join(GRAPH_FILE);
    let graph = match library.request("GET", &graph_path(project), None).await {
        Ok(graph) => graph,
        Err(error) => {
            let _ = fs::remove_file(&file);
            return Err(error);
        }
    };
    let named = |id: &Value| {
        id.as_str()
            .and_then(|id| shelf.file_of(id))
            .map(str::to_owned)
    };
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let list = |value: &Value| {
        value
            .as_array()
            .into_iter()
            .flatten()
            .map(text)
            .collect::<Vec<_>>()
    };
    let ideas = graph["ideas"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|idea| Idea {
            id: text(&idea["id"]),
            title: text(&idea["title"]),
            icon: text(&idea["icon"]),
            builds_on: list(&idea["buildsOn"]),
            sources: idea["sources"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(named)
                .collect(),
            questions: idea["questions"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|question| Question {
                    source: named(&question["source"]),
                    format: text(&question["format"]),
                    text: text(&question["text"]),
                })
                .collect(),
        })
        .collect();
    let text = serde_json::to_string_pretty(&File { ideas }).map_err(|error| error.to_string())?;
    fs::write(&file, &text).map_err(|error| format!("couldn't lay out the idea graph: {error}"))?;
    Ok(Laid {
        text,
        current: graph["current"].as_str().map(str::to_owned),
    })
}

/// Tells the agent where the graph is and how it's written.
pub fn note() -> String {
    format!(
        "<idea_graph>\nThe project's idea graph is `{GRAPH_FILE}` in your folder. Change it by \
         rewriting the file; LearnShell takes it in when you're done and refuses a graph with a \
         doubled id, a link to a missing idea or ideas that build on each other in a circle. \
         Its shape:\n\n\
         {{ \"ideas\": [ {{\n  \"id\": \"chain-rule\",\n  \"title\": \"Chain rule\",\n  \
         \"icon\": \"chain\",\n  \"buildsOn\": [\"derivative\"],\n  \
         \"sources\": [\"Lecture 3.md\", \"Mock exam 2025.md\"],\n  \
         \"questions\": [ {{ \"source\": \"Mock exam 2025.md\", \"format\": \"multiple choice, one \
         right answer\", \"text\": \"The question, with its answers\" }} ]\n}} ] }}\n\n\
         - `id`: short, lowercase, unique. Keep an existing idea's id and title, since the \
         learner's lessons and memory of it hang on them; change them only when the learner asks.\n\
         - `buildsOn`: the ids of the ideas this one needs first.\n\
         - `sources`: file names in `sources/` that the idea was built from. Its lessons teach \
         from exactly these.\n\
         - `questions`: the questions on this idea from practice exams, each with its source \
         file, its format in the exam's words, and its full text.\n\
         - `icon`: one of {ICONS}.\n\
         </idea_graph>"
    )
}

/// Takes the agent's `graph.json` back into the project's graph, its sources named by the files
/// in `ids`, and returns the source names it didn't know.
pub async fn take_back(
    library: &Library,
    folder: &Path,
    project: &str,
    laid: Laid,
    ids: &HashMap<String, String>,
) -> Result<Vec<String>, String> {
    let Some(text) = chat::written_by_agent(&folder.join(GRAPH_FILE)) else {
        return Ok(Vec::new());
    };
    if text == laid.text {
        return Ok(Vec::new());
    }
    let file: File = serde_json::from_str(&text)
        .map_err(|error| format!("{GRAPH_FILE} isn't valid: {error}"))?;
    let mut unknown = Vec::new();
    let mut id_of = |name: &str| {
        let name = name.trim().trim_start_matches("sources/");
        let id = ids.get(name).cloned();
        if id.is_none() && !unknown.iter().any(|known| known == name) {
            unknown.push(name.to_owned());
        }
        id
    };
    let ideas: Vec<Value> = file
        .ideas
        .iter()
        .map(|idea| {
            json!({
                "id": idea.id,
                "title": idea.title,
                "icon": idea.icon,
                "buildsOn": idea.builds_on,
                "sources": idea.sources.iter().filter_map(|name| id_of(name)).collect::<Vec<_>>(),
                "questions": idea.questions.iter().map(|question| json!({
                    "source": question.source.as_deref().and_then(&mut id_of),
                    "format": question.format,
                    "text": question.text,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let current = laid
        .current
        .filter(|current| file.ideas.iter().any(|idea| &idea.id == current));
    library
        .request(
            "PUT",
            &graph_path(project),
            Some(&json!({ "current": current, "ideas": ideas })),
        )
        .await?;
    Ok(unknown)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tempfile::TempDir;

    use super::{lay_out, take_back};
    use crate::{knowledge, library::Library};

    #[tokio::test]
    async fn an_agents_graph_comes_back_with_its_sources() {
        let dir = TempDir::new().unwrap();
        let library = Library::open(dir.path()).await.unwrap();
        library
            .seed_local(&json!({
                "categories": [{ "id": "c1", "name": "University" }],
                "projects": [{ "id": "db", "categoryId": "c1", "name": "Databases", "icon": "database",
                               "color": "#22d3ee", "goal": "", "exam": null }]
            }))
            .await
            .unwrap();
        let source = json!({ "title": "Lecture 1", "kind": "notes", "text": "Tables and keys." });
        let lecture = library
            .request("POST", "/projects/db/sources", Some(&source))
            .await
            .unwrap();
        let graph = json!({ "current": "tables", "ideas": [
            { "id": "tables", "title": "Tables", "icon": "table", "state": "solid",
              "sources": [lecture["id"]] }
        ]});
        library
            .request("PUT", "/projects/db/graph", Some(&graph))
            .await
            .unwrap();

        let folder = dir.path().join("agent");
        let shelf = knowledge::lay_out(&library, &folder, "db").await.unwrap();
        let laid = lay_out(&library, &folder, "db", &shelf).await.unwrap();
        let file = folder.join("graph.json");
        let written: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(written["ideas"][0]["sources"], json!(["Lecture 1.md"]));
        assert_eq!(written["ideas"][0].get("state"), None, "lessons judge it");

        // What an agent does after a practice exam came in: a new source and a reshaped graph.
        std::fs::write(folder.join("sources/Mock exam.md"), "1. What is a key?").unwrap();
        std::fs::write(
            &file,
            r#"{ "ideas": [
                { "id": "tables", "title": "Tables", "icon": "table", "sources": ["sources/Lecture 1.md"] },
                { "id": "keys", "title": "Keys", "buildsOn": ["tables"],
                  "sources": ["Lecture 1.md", "Mock exam.md", "Lecture 9.md"],
                  "questions": [{ "source": "Mock exam.md", "format": "open", "text": "What is a key?" }] }
            ] }"#,
        )
        .unwrap();
        let ids = knowledge::take_back(&library, &folder, "db", shelf)
            .await
            .unwrap();
        let unknown = take_back(&library, &folder, "db", laid, &ids)
            .await
            .unwrap();
        assert_eq!(unknown, ["Lecture 9.md"]);

        let graph = library
            .request("GET", "/projects/db/graph", None)
            .await
            .unwrap();
        let exam = &ids["Mock exam.md"];
        assert_eq!(graph["current"], "tables");
        assert_eq!(
            graph["ideas"][0]["state"], "solid",
            "a kept idea keeps its state"
        );
        assert_eq!(graph["ideas"][1]["icon"], "sparkle");
        assert_eq!(graph["ideas"][1]["buildsOn"], json!(["tables"]));
        assert_eq!(graph["ideas"][1]["sources"], json!([lecture["id"], exam]));
        assert_eq!(graph["ideas"][1]["questions"][0]["source"], json!(exam));

        // Untouched, nothing is written; broken, the graph stays as it was.
        let shelf = knowledge::lay_out(&library, &folder, "db").await.unwrap();
        let laid = lay_out(&library, &folder, "db", &shelf).await.unwrap();
        std::fs::write(&file, "{ not json").unwrap();
        assert!(
            take_back(&library, &folder, "db", laid, &ids)
                .await
                .is_err()
        );
        let after = library
            .request("GET", "/projects/db/graph", None)
            .await
            .unwrap();
        assert_eq!(after, graph);
    }
}
