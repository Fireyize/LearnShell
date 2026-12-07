//! A project's knowledge base, seen from this computer: files, web pages and pasted text become
//! sources, and the sources are laid out as files in the project's agent folder, where its agents
//! read them. The project chat's agent may also change them there: write a new file, edit one,
//! empty one to remove it, or change the order in `sources-order.txt`. LearnShell takes those
//! changes back into the knowledge base once the agent is done.
//!
//! A source's original file stays on the computer it was added on, in `originals`, so agents can
//! open a PDF or an image themselves.

use std::{
    collections::HashMap,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use learnshell_agents::attachments::{self, Kind};
use serde::Serialize;
use serde_json::{Value, json};

use crate::{chat, library::Library};

/// Where the sources are laid out for the agents, one file each.
const SOURCES_DIR: &str = "sources";
/// The sources' order, one file name per line.
const ORDER_FILE: &str = "sources-order.txt";
/// Where the original files are kept.
const ORIGINALS_DIR: &str = "originals";
/// Larger pages are no article.
const PAGE_MAX: usize = 20 * 1024 * 1024;
/// How long a title made from pasted text gets.
const TITLE_CHARS: usize = 80;
/// What every page request says about itself.
const USER_AGENT: &str = concat!(
    "LearnShell/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/Fireyize/LearnShell)"
);

/// Keeps a project's sources from being laid out again while an agent is changing them.
#[derive(Default)]
pub struct Locks(Mutex<HashMap<String, Arc<tauri::async_runtime::Mutex<()>>>>);

impl Locks {
    pub fn of(&self, project: &str) -> Arc<tauri::async_runtime::Mutex<()>> {
        self.0
            .lock()
            .expect("knowledge locks")
            .entry(project.to_owned())
            .or_default()
            .clone()
    }
}

/// Where a project's sources are listed.
pub fn sources_path(project: &str) -> String {
    format!("/projects/{}/sources", chat::encoded(project))
}

/// What adding several files did.
#[derive(Serialize)]
pub struct Added {
    pub added: usize,
    /// Why some files couldn't be added.
    pub problems: Vec<String>,
}

/// Adds each file as a source, in the order given, keeping its original in the project's folder.
pub async fn add_files(
    library: &Library,
    folder: &Path,
    project: &str,
    paths: Vec<PathBuf>,
) -> Result<Added, String> {
    let mut added = Added {
        added: 0,
        problems: Vec::new(),
    };
    for path in paths {
        let name = file_name(&path);
        let originals = folder.join(ORIGINALS_DIR);
        let source = tauri::async_runtime::spawn_blocking(move || read_file(&originals, &path))
            .await
            .map_err(|error| error.to_string())?;
        match source {
            Ok(source) => {
                library
                    .request("POST", &sources_path(project), Some(&source))
                    .await?;
                added.added += 1;
            }
            Err(error) => added.problems.push(format!("{name}: {error}")),
        }
    }
    Ok(added)
}

/// Adds the page at `address` as a source: an article's text, a text file or a PDF. A YouTube video
/// comes with its title only, since YouTube shares transcripts only with its own apps.
pub async fn add_link(
    library: &Library,
    http: &reqwest::Client,
    project: &str,
    address: &str,
) -> Result<Value, String> {
    let url = reqwest::Url::parse(address.trim()).map_err(|_| "that isn't a web address")?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("only web addresses can be added".into());
    }
    let source = if is_youtube(&url) {
        video(http, &url).await?
    } else {
        page(http, &url).await?
    };
    library
        .request("POST", &sources_path(project), Some(&source))
        .await
}

/// Adds pasted text as a source, named by its first line.
pub async fn add_text(library: &Library, project: &str, text: &str) -> Result<Value, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("there's no text to add".into());
    }
    let source = json!({ "title": title_from_text(text), "kind": "notes", "text": text });
    library
        .request("POST", &sources_path(project), Some(&source))
        .await
}

/// The sources as laid out for an agent, to see afterwards what it changed.
pub struct Shelf {
    laid: Vec<Laid>,
    order: String,
}

impl Shelf {
    /// The file a source was laid out in.
    pub fn file_of(&self, id: &str) -> Option<&str> {
        self.laid
            .iter()
            .find(|laid| laid.id == id)
            .map(|laid| laid.file.as_str())
    }
}

struct Laid {
    file: String,
    id: String,
    title: String,
    kind: String,
    origin: String,
    text: String,
}

/// Writes the project's sources into its folder, one file each, with their order, and returns what
/// was written. An error when the data can't be read, for example on a server from before sources;
/// then the folder is left as it is.
pub async fn lay_out(library: &Library, folder: &Path, project: &str) -> Result<Shelf, String> {
    let sources = library
        .request("GET", &format!("{}/texts", sources_path(project)), None)
        .await?;
    let mut laid = Vec::new();
    for source in sources.as_array().into_iter().flatten() {
        let text = |key: &str| source[key].as_str().unwrap_or_default().to_owned();
        let title = text("title");
        let taken: Vec<&str> = laid.iter().map(|laid: &Laid| laid.file.as_str()).collect();
        laid.push(Laid {
            file: free_file_name(&title, &taken),
            id: text("id"),
            title,
            kind: text("kind"),
            origin: text("origin"),
            text: text("text"),
        });
    }
    let order: String = laid.iter().fold(String::new(), |mut order, laid| {
        order.push_str(&laid.file);
        order.push('\n');
        order
    });
    let dir = folder.join(SOURCES_DIR);
    let _ = fs::remove_dir_all(&dir);
    let written = |error: std::io::Error| format!("couldn't lay out the sources: {error}");
    fs::create_dir_all(&dir).map_err(written)?;
    for source in &laid {
        fs::write(dir.join(&source.file), &source.text).map_err(written)?;
    }
    fs::write(folder.join(ORDER_FILE), &order).map_err(written)?;
    Ok(Shelf { laid, order })
}

/// Tells an agent what the knowledge base holds and where.
pub fn note(shelf: &Shelf, may_change: bool) -> String {
    let mut note = String::from("<knowledge_base>\n");
    if shelf.laid.is_empty() {
        note.push_str("The project's knowledge base is empty so far.\n");
    } else {
        note.push_str(
            "The project's knowledge base: its sources, in the order they're best learned in. Each \
             source's text is a file in `sources/`. Where a source came from a file, the original \
             is in `originals/`; open it when the text isn't enough, for example for an image or a \
             scanned PDF.\n\n",
        );
        for source in &shelf.laid {
            let _ = write!(note, "- sources/{} ({}", source.file, source.kind);
            if source.origin.contains("://") {
                let _ = write!(note, ", from {}", source.origin);
            } else if !source.origin.is_empty() {
                let _ = write!(note, ", original: originals/{}", source.origin);
            }
            let _ = writeln!(note, ", {} characters)", source.text.chars().count());
        }
    }
    if may_change {
        note.push_str(
            "\nYou may change the knowledge base when the learner asks, or when it clearly helps \
             them learn: write a new Markdown file in `sources/` to add a source (named by its \
             title), edit a file to change one, or empty a file to remove it. The order is \
             `sources-order.txt`, one file name per line; rewrite it to change the order. LearnShell \
             takes your changes in when you're done. Say in your answer what you changed.\n",
        );
    }
    note.push_str("</knowledge_base>");
    note
}

/// Takes what the agent changed in the laid-out sources back into the knowledge base, and returns
/// every source's id by the file name it has now.
pub async fn take_back(
    library: &Library,
    folder: &Path,
    project: &str,
    shelf: Shelf,
) -> Result<HashMap<String, String>, String> {
    let dir = folder.join(SOURCES_DIR);
    let mut found: HashMap<String, String> = HashMap::new();
    for entry in fs::read_dir(&dir)
        .map_err(|error| error.to_string())?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Ok(text) = fs::read_to_string(entry.path()) {
            found.insert(name, text);
        }
    }
    let path = sources_path(project);
    // Every source's file name now, by id, to apply the order.
    let mut files: HashMap<String, String> = HashMap::new();
    let mut gone = Vec::new();
    for laid in shelf.laid {
        match found.remove(&laid.file) {
            Some(text) if text.trim().is_empty() => gone.push(laid),
            Some(text) => {
                if text != laid.text {
                    update(library, &path, &laid, &laid.title, &text).await?;
                }
                files.insert(laid.id.clone(), laid.file);
            }
            None => gone.push(laid),
        }
    }
    // A new file with a removed source's text is that source, renamed.
    for laid in gone {
        let renamed = found
            .iter()
            .find(|(_, text)| **text == laid.text && !text.trim().is_empty())
            .map(|(name, _)| name.clone());
        if let Some(name) = renamed {
            let text = found.remove(&name).unwrap_or_default();
            update(library, &path, &laid, &title_from_file(&name), &text).await?;
            files.insert(laid.id.clone(), name);
        } else {
            let _ = library
                .request(
                    "DELETE",
                    &format!("{path}/{}", chat::encoded(&laid.id)),
                    None,
                )
                .await;
        }
    }
    let mut new: Vec<(String, String)> = found
        .into_iter()
        .filter(|(_, text)| !text.trim().is_empty())
        .collect();
    new.sort();
    for (name, text) in new {
        let source = json!({ "title": title_from_file(&name), "kind": "notes", "text": text });
        let added = library.request("POST", &path, Some(&source)).await?;
        if let Some(id) = added["id"].as_str() {
            files.insert(id.to_owned(), name);
        }
    }
    let order = fs::read_to_string(folder.join(ORDER_FILE)).unwrap_or_default();
    if order != shelf.order {
        reorder(library, &path, &order, &files).await?;
    }
    Ok(files.into_iter().map(|(id, file)| (file, id)).collect())
}

/// Puts the sources in the order of the file names in `order`. Sources it doesn't name keep their
/// place after the named ones.
async fn reorder(
    library: &Library,
    path: &str,
    order: &str,
    files: &HashMap<String, String>,
) -> Result<(), String> {
    let place: HashMap<&str, usize> = order
        .lines()
        .map(str::trim)
        .enumerate()
        .map(|(at, name)| (name, at))
        .collect();
    let current = library.request("GET", path, None).await?;
    let mut ids: Vec<(usize, usize, String)> = current
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(at, source)| {
            let id = source["id"].as_str()?.to_owned();
            let named = files
                .get(&id)
                .and_then(|file| place.get(file.as_str()))
                .copied()
                .unwrap_or(usize::MAX);
            Some((named, at, id))
        })
        .collect();
    ids.sort();
    let ids: Vec<String> = ids.into_iter().map(|(_, _, id)| id).collect();
    library
        .request(
            "PUT",
            &format!("{path}/order"),
            Some(&json!({ "ids": ids })),
        )
        .await
        .map(|_| ())
}

async fn update(
    library: &Library,
    path: &str,
    laid: &Laid,
    title: &str,
    text: &str,
) -> Result<(), String> {
    let source = json!({ "title": title, "kind": laid.kind, "origin": laid.origin, "text": text });
    library
        .request(
            "PUT",
            &format!("{path}/{}", chat::encoded(&laid.id)),
            Some(&source),
        )
        .await
        .map(|_| ())
}

/// A source from a file: its original copied into `originals`, its text read out.
fn read_file(originals: &Path, path: &Path) -> Result<Value, String> {
    let kind = attachments::check(path)?;
    fs::create_dir_all(originals).map_err(|error| format!("couldn't keep it: {error}"))?;
    let stored = chat::free_name(originals, &file_name(path));
    let copy = originals.join(&stored);
    fs::copy(path, &copy).map_err(|error| format!("couldn't keep it: {error}"))?;
    let is_html = Path::new(&stored).extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("html") || extension.eq_ignore_ascii_case("htm")
    });
    let text = match kind {
        Kind::Image => String::new(),
        Kind::Text => {
            let text =
                fs::read_to_string(&copy).map_err(|error| format!("couldn't read it: {error}"))?;
            if is_html { html_text(&text).1 } else { text }
        }
        // A scanned PDF has no text; the agent opens the original instead.
        Kind::Pdf => attachments::text_version(&copy, kind)
            .ok()
            .flatten()
            .unwrap_or_default(),
        Kind::Word | Kind::PowerPoint => match attachments::text_version(&copy, kind) {
            Ok(text) => text.unwrap_or_default(),
            Err(error) => {
                let _ = fs::remove_file(&copy);
                return Err(error);
            }
        },
    };
    let source_kind = match kind {
        Kind::Image => "image",
        Kind::Pdf => "pdf",
        Kind::PowerPoint => "slides",
        Kind::Word | Kind::Text => "document",
    };
    Ok(json!({
        "title": title_from_file(&stored),
        "kind": source_kind,
        "origin": stored,
        "text": text,
    }))
}

/// A web page's text, from an article, a text file or a PDF.
async fn page(http: &reqwest::Client, url: &reqwest::Url) -> Result<Value, String> {
    let response = http
        .get(url.clone())
        .header(reqwest::header::USER_AGENT, USER_AGENT)
        .send()
        .await
        .map_err(|error| format!("couldn't open the page: {error}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "the page answered with status {}",
            response.status().as_u16()
        ));
    }
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_lowercase();
    let bytes = response
        .bytes()
        .await
        .map_err(|error| format!("couldn't read the page: {error}"))?;
    if bytes.len() > PAGE_MAX {
        return Err("the page is too large".into());
    }
    let fallback_title = url_title(url);
    let (title, text) = if content_type.contains("pdf") {
        (fallback_title, pdf_text(&bytes)?)
    } else if content_type.contains("html") || content_type.is_empty() {
        let (title, text) = html_text(&String::from_utf8_lossy(&bytes));
        (title.unwrap_or(fallback_title), text)
    } else if content_type.starts_with("text/") {
        (fallback_title, String::from_utf8_lossy(&bytes).into_owned())
    } else {
        return Err("LearnShell can't read this kind of page yet".into());
    };
    if text.trim().is_empty() {
        return Err("the page has no text LearnShell can read".into());
    }
    Ok(json!({ "title": title, "kind": "web", "origin": url.as_str(), "text": text.trim() }))
}

fn pdf_text(bytes: &[u8]) -> Result<String, String> {
    let file = std::env::temp_dir().join(format!("learnshell-page-{}.pdf", std::process::id()));
    fs::write(&file, bytes).map_err(|error| error.to_string())?;
    let text = attachments::text_version(&file, Kind::Pdf);
    let _ = fs::remove_file(&file);
    Ok(text?.unwrap_or_default())
}

/// A YouTube video with its title and channel, through YouTube's public oEmbed address.
async fn video(http: &reqwest::Client, url: &reqwest::Url) -> Result<Value, String> {
    let mut oembed = reqwest::Url::parse("https://www.youtube.com/oembed").expect("valid address");
    oembed
        .query_pairs_mut()
        .append_pair("format", "json")
        .append_pair("url", url.as_str());
    let info: Value = http
        .get(oembed)
        .header(reqwest::header::USER_AGENT, USER_AGENT)
        .send()
        .await
        .map_err(|error| format!("couldn't reach YouTube: {error}"))?
        .error_for_status()
        .map_err(|_| "YouTube doesn't know this video, or it's private")?
        .json()
        .await
        .map_err(|_| "YouTube answered with something unexpected")?;
    let title = info["title"].as_str().unwrap_or("YouTube video");
    let channel = info["author_name"].as_str().unwrap_or_default();
    Ok(json!({
        "title": title,
        "kind": "video",
        "origin": url.as_str(),
        "text": if channel.is_empty() { String::new() } else { format!("A video by {channel}.") },
    }))
}

fn is_youtube(url: &reqwest::Url) -> bool {
    url.host_str().is_some_and(|host| {
        let host = host.trim_start_matches("www.").trim_start_matches("m.");
        host == "youtube.com" || host == "youtu.be" || host == "music.youtube.com"
    })
}

/// A page's title and its main text as Markdown, without menus, footers and scripts.
fn html_text(html: &str) -> (Option<String>, String) {
    let document = scraper::Html::parse_document(html);
    let select = |css: &str| scraper::Selector::parse(css).ok();
    let title = select(r#"meta[property="og:title"]"#)
        .and_then(|selector| {
            document
                .select(&selector)
                .next()
                .and_then(|meta| meta.value().attr("content").map(str::to_owned))
        })
        .or_else(|| {
            select("title").and_then(|selector| {
                document
                    .select(&selector)
                    .next()
                    .map(|title| title.text().collect::<String>())
            })
        })
        .map(|title| title.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|title| !title.is_empty());
    let main = ["article", "main", "[role=main]", "body"]
        .into_iter()
        .filter_map(select)
        .find_map(|selector| {
            document
                .select(&selector)
                .next()
                .map(|element| element.html())
        })
        .unwrap_or_else(|| html.to_owned());
    let converter = htmd::HtmlToMarkdown::builder()
        .skip_tags(vec![
            "script", "style", "nav", "footer", "header", "aside", "form", "noscript", "svg",
            "iframe", "button", "img",
        ])
        .build();
    let markdown = converter.convert(&main).unwrap_or_default();
    (title, tidy(&markdown))
}

/// No more than one empty line in a row, and no spaces at line ends.
fn tidy(text: &str) -> String {
    let mut tidy = String::new();
    let mut empty = 0;
    for line in text.lines().map(str::trim_end) {
        if line.trim().is_empty() {
            empty += 1;
            if empty > 1 {
                continue;
            }
        } else {
            empty = 0;
        }
        tidy.push_str(line);
        tidy.push('\n');
    }
    tidy.trim().to_owned()
}

/// A title from an address: its last path part, or its host.
fn url_title(url: &reqwest::Url) -> String {
    url.path_segments()
        .and_then(|mut segments| segments.rfind(|segment| !segment.is_empty()))
        .map(|segment| title_from_file(&segment.replace(['-', '_'], " ")))
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| url.host_str().unwrap_or("Web page").to_owned())
}

/// The first line of pasted text, shortened, without Markdown heading marks.
fn title_from_text(text: &str) -> String {
    let line = text
        .lines()
        .map(|line| line.trim().trim_start_matches('#').trim())
        .find(|line| !line.is_empty())
        .unwrap_or("Notes");
    let mut title: String = line.chars().take(TITLE_CHARS).collect();
    if line.chars().count() > TITLE_CHARS {
        title.push('…');
    }
    title
}

/// A file's name without its extension.
fn title_from_file(name: &str) -> String {
    let stem = Path::new(name).file_stem().map_or_else(
        || name.to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    stem.trim().to_owned()
}

/// A file name for a source's text, from its title, that `taken` doesn't have yet.
fn free_file_name(title: &str, taken: &[&str]) -> String {
    let base: String = chat::safe_file_name(title)
        .chars()
        .take(TITLE_CHARS)
        .collect();
    let base = if base.is_empty() {
        "Source".to_owned()
    } else {
        base
    };
    let first = format!("{base}.md");
    if !taken.contains(&first.as_str()) {
        return first;
    }
    (2..=taken.len() + 2)
        .map(|n| format!("{base} ({n}).md"))
        .find(|name| !taken.contains(&name.as_str()))
        .expect("one of these is free")
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use tempfile::TempDir;

    use super::{free_file_name, html_text, lay_out, note, read_file, take_back, title_from_text};
    use crate::library::Library;

    async fn library_with_project(dir: &TempDir) -> Library {
        let library = Library::open(dir.path()).await.unwrap();
        library
            .seed_local(&json!({
                "categories": [{ "id": "c1", "name": "University" }],
                "projects": [{ "id": "db", "categoryId": "c1", "name": "Databases", "icon": "database",
                               "color": "#22d3ee", "goal": "", "exam": null }]
            }))
            .await
            .unwrap();
        library
    }

    async fn add(library: &Library, title: &str, text: &str) {
        let source = json!({ "title": title, "kind": "pdf", "origin": format!("{title}.pdf"), "text": text });
        library
            .request("POST", "/projects/db/sources", Some(&source))
            .await
            .unwrap();
    }

    fn titles(sources: &Value) -> Vec<String> {
        sources
            .as_array()
            .unwrap()
            .iter()
            .map(|source| source["title"].as_str().unwrap().to_owned())
            .collect()
    }

    #[tokio::test]
    async fn an_agents_changes_come_back_into_the_knowledge_base() {
        let dir = TempDir::new().unwrap();
        let library = library_with_project(&dir).await;
        for (title, text) in [
            ("Lecture 1", "Tables."),
            ("Lecture 2", "Keys."),
            ("Lecture 3", "Joins."),
        ] {
            add(&library, title, text).await;
        }
        let folder = dir.path().join("agent");
        let shelf = lay_out(&library, &folder, "db").await.unwrap();
        let sources = folder.join("sources");
        assert_eq!(
            std::fs::read_to_string(sources.join("Lecture 2.md")).unwrap(),
            "Keys."
        );
        let told = note(&shelf, true);
        assert!(told.contains(
            "- sources/Lecture 1.md (pdf, original: originals/Lecture 1.pdf, 7 characters)"
        ));

        // What an agent does: edit one, empty one, rename one, write one, and change the order.
        std::fs::write(sources.join("Lecture 1.md"), "Tables, rows and columns.").unwrap();
        std::fs::write(sources.join("Lecture 2.md"), "").unwrap();
        std::fs::remove_file(sources.join("Lecture 3.md")).unwrap();
        std::fs::write(sources.join("Joins.md"), "Joins.").unwrap();
        std::fs::write(sources.join("Summary.md"), "Everything in short.").unwrap();
        std::fs::write(
            folder.join("sources-order.txt"),
            "Summary.md\nJoins.md\nLecture 1.md\n",
        )
        .unwrap();
        let ids = take_back(&library, &folder, "db", shelf).await.unwrap();
        assert_eq!(ids.len(), 3, "every source by its file name now");
        assert!(ids.contains_key("Joins.md") && ids.contains_key("Summary.md"));

        let list = library
            .request("GET", "/projects/db/sources/texts", None)
            .await
            .unwrap();
        assert_eq!(titles(&list), ["Summary", "Joins", "Lecture 1"]);
        assert_eq!(list[0]["kind"], "notes", "a new file is the agent's notes");
        assert_eq!(list[1]["kind"], "pdf", "a renamed source keeps what it is");
        assert_eq!(list[1]["origin"], "Lecture 3.pdf");
        assert_eq!(list[2]["text"], "Tables, rows and columns.");

        let shelf = lay_out(&library, &folder, "db").await.unwrap();
        take_back(&library, &folder, "db", shelf).await.unwrap();
        let again = library
            .request("GET", "/projects/db/sources/texts", None)
            .await
            .unwrap();
        assert_eq!(again, list, "nothing changed");
    }

    #[test]
    fn files_become_sources_with_their_text_and_original() {
        let dir = TempDir::new().unwrap();
        let page = dir.path().join("Normal forms.html");
        std::fs::write(
            &page,
            "<html><head><title>Normal forms</title></head><body><nav>Menu</nav>\
             <article><h1>Normal forms</h1><p>A table is in <b>1NF</b> when…</p></article></body></html>",
        )
        .unwrap();
        let originals = dir.path().join("originals");
        let source = read_file(&originals, &page).unwrap();
        assert_eq!(source["title"], "Normal forms");
        assert_eq!(source["kind"], "document");
        assert_eq!(
            source["text"],
            "# Normal forms\n\nA table is in **1NF** when…"
        );
        assert!(originals.join("Normal forms.html").exists());
        assert!(read_file(&originals, &dir.path().join("missing.pdf")).is_err());
    }

    #[test]
    fn a_page_keeps_its_article_and_title() {
        let (title, text) = html_text(
            r#"<html><head><meta property="og:title" content="B-trees  explained"></head>
               <body><header>Site</header><main><p>One</p><script>x()</script><p>Two</p></main>
               <footer>(c)</footer></body></html>"#,
        );
        assert_eq!(title.as_deref(), Some("B-trees explained"));
        assert_eq!(text, "One\n\nTwo");
    }

    #[test]
    fn names_and_titles_are_tidy() {
        assert_eq!(
            title_from_text("\n## Joins: inner and outer\nmore"),
            "Joins: inner and outer"
        );
        assert_eq!(free_file_name("Lecture 1", &[]), "Lecture 1.md");
        assert_eq!(
            free_file_name("Lecture 1", &["Lecture 1.md"]),
            "Lecture 1 (2).md"
        );
        assert_eq!(free_file_name("a/b: c?", &[]), "a_b_ c_.md");
    }
}
