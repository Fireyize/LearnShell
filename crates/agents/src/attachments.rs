//! Files the learner attaches to a chat message. Agents see images and read PDFs and text files
//! themselves; for Word documents and slide decks, and as a lighter way into a PDF, LearnShell
//! pulls out the text first, so nothing needs to be installed.

use std::{
    fmt::Write as _,
    fs,
    io::{Cursor, Read},
    path::Path,
};

use quick_xml::{Reader, events::Event};
use zip::ZipArchive;

/// The largest file that can be attached.
pub const SIZE_MAX: u64 = 50 * 1024 * 1024;

/// The largest part of a Word document or slide deck that gets unpacked, so a broken file can't fill
/// the memory.
const PART_MAX: u64 = 100 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Image,
    Pdf,
    Word,
    PowerPoint,
    Text,
}

/// The extensions of the pictures agents can see.
const IMAGES: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];

/// Whether `path` names a picture agents can see, by its extension.
#[must_use]
pub fn is_image(path: &Path) -> bool {
    IMAGES.contains(&extension(path).as_str())
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_lowercase()
}

/// What kind of file `path` is, or why it can't be attached.
///
/// # Errors
/// If it's a folder, too large, unreadable, or a kind of file agents can't read.
pub fn check(path: &Path) -> Result<Kind, String> {
    let metadata = fs::metadata(path).map_err(|error| format!("couldn't open it: {error}"))?;
    if metadata.is_dir() {
        return Err("folders can't be attached".into());
    }
    if metadata.len() > SIZE_MAX {
        return Err(format!("it's larger than {} MB", SIZE_MAX / 1024 / 1024));
    }
    match extension(path).as_str() {
        image if IMAGES.contains(&image) => Ok(Kind::Image),
        "pdf" => Ok(Kind::Pdf),
        "docx" => Ok(Kind::Word),
        "pptx" => Ok(Kind::PowerPoint),
        "doc" => Err("save it as .docx first".into()),
        "ppt" => Err("save it as .pptx first".into()),
        _ => {
            let bytes = fs::read(path).map_err(|error| format!("couldn't read it: {error}"))?;
            match std::str::from_utf8(&bytes) {
                Ok(text) if !text.contains('\0') => Ok(Kind::Text),
                _ => Err("LearnShell can't read this kind of file yet".into()),
            }
        }
    }
}

/// The text of a document, for agents that can't open it themselves. `None` when there's nothing
/// to add: images and text files are read as they are, and a scanned PDF has no text in it.
///
/// # Errors
/// If the document is damaged or locked.
pub fn text_version(path: &Path, kind: Kind) -> Result<Option<String>, String> {
    let text = match kind {
        Kind::Image | Kind::Text => return Ok(None),
        Kind::Pdf => pdf_text(path)?,
        Kind::Word => word_text(path)?,
        Kind::PowerPoint => slides_text(path)?,
    };
    let text = text.trim();
    Ok((!text.is_empty()).then(|| text.to_owned()))
}

fn pdf_text(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|error| format!("couldn't read it: {error}"))?;
    // The PDF reader can panic on an unusual file; that should only cost this file.
    std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(&bytes))
        .map_err(|_| "couldn't read this PDF".to_owned())?
        .map_err(|error| format!("couldn't read this PDF: {error}"))
}

fn word_text(path: &Path) -> Result<String, String> {
    let mut archive = open_zip(path)?;
    Ok(xml_text(&part(&mut archive, "word/document.xml")?))
}

/// Each slide's text, then its speaker notes, in the slides' order.
fn slides_text(path: &Path) -> Result<String, String> {
    let mut archive = open_zip(path)?;
    let mut slides: Vec<(u32, String)> = archive
        .file_names()
        .filter_map(|name| {
            let name = name.ok()?;
            let number = name
                .strip_prefix("ppt/slides/slide")?
                .strip_suffix(".xml")?
                .parse()
                .ok()?;
            Some((number, name.into_owned()))
        })
        .collect();
    slides.sort_unstable();
    let mut text = String::new();
    for (number, name) in slides {
        let _ = write!(text, "## Slide {number}\n\n");
        text.push_str(xml_text(&part(&mut archive, &name)?).trim());
        text.push_str("\n\n");
        if let Some(notes) = notes_of(&mut archive, number) {
            let notes = xml_text(&part(&mut archive, &notes)?);
            if !notes.trim().is_empty() {
                let _ = write!(text, "Speaker notes:\n\n{}\n\n", notes.trim());
            }
        }
    }
    Ok(text)
}

/// Where a slide's speaker notes are, from the slide's links to other parts.
fn notes_of(archive: &mut ZipArchive<Cursor<Vec<u8>>>, slide: u32) -> Option<String> {
    let links = part(archive, &format!("ppt/slides/_rels/slide{slide}.xml.rels")).ok()?;
    let mut reader = Reader::from_str(&links);
    loop {
        match reader.read_event().ok()? {
            Event::Start(link) | Event::Empty(link)
                if link.local_name().as_ref() == "Relationship" =>
            {
                let target = link
                    .attributes()
                    .flatten()
                    .find(|attribute| attribute.key.as_ref() == "Target")?;
                let target = target.value.into_owned();
                if let Some(file) = target.strip_prefix("../notesSlides/") {
                    return Some(format!("ppt/notesSlides/{file}"));
                }
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

fn open_zip(path: &Path) -> Result<ZipArchive<Cursor<Vec<u8>>>, String> {
    let bytes = fs::read(path).map_err(|error| format!("couldn't read it: {error}"))?;
    ZipArchive::new(Cursor::new(bytes)).map_err(|_| "the file is damaged".to_owned())
}

/// One XML part of a Word document or slide deck.
fn part(archive: &mut ZipArchive<Cursor<Vec<u8>>>, name: &str) -> Result<String, String> {
    let file = archive
        .by_name(name)
        .map_err(|_| "the file is damaged".to_owned())?;
    let mut text = String::new();
    file.take(PART_MAX)
        .read_to_string(&mut text)
        .map_err(|_| "the file is damaged".to_owned())?;
    Ok(text)
}

/// The words in Office XML: text runs (`t`), with tabs, line breaks, and a new line after each
/// paragraph (`p`).
fn xml_text(xml: &str) -> String {
    let mut reader = Reader::from_str(xml);
    let mut text = String::new();
    let mut in_run = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag)) => match tag.local_name().as_ref() {
                "t" => in_run = true,
                "tab" => text.push('\t'),
                "br" | "cr" => text.push('\n'),
                _ => {}
            },
            Ok(Event::Empty(tag)) => match tag.local_name().as_ref() {
                "tab" => text.push('\t'),
                "br" | "cr" => text.push('\n'),
                _ => {}
            },
            Ok(Event::End(tag)) => match tag.local_name().as_ref() {
                "t" => in_run = false,
                "p" => text.push('\n'),
                _ => {}
            },
            Ok(Event::Text(run)) if in_run => text.push_str(&run.xml10_content()),
            Ok(Event::CData(run)) if in_run => text.push_str(&run),
            Ok(Event::GeneralRef(entity)) if in_run => {
                if let Ok(Some(character)) = entity.resolve_char_ref() {
                    text.push(character);
                } else if let Some(character) = match &*entity {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ => None,
                } {
                    text.push(character);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use tempfile::TempDir;
    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::{Kind, check, text_version, xml_text};

    fn office_file(dir: &TempDir, name: &str, parts: &[(&str, &str)]) -> std::path::PathBuf {
        let path = dir.path().join(name);
        let mut zip = ZipWriter::new(std::fs::File::create(&path).unwrap());
        for (part, content) in parts {
            zip.start_file(*part, SimpleFileOptions::default()).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    #[test]
    fn office_xml_keeps_words_paragraphs_and_entities() {
        let xml = r#"<w:document xmlns:w="w"><w:body>
            <w:p><w:r><w:t>Chain</w:t></w:r><w:r><w:t xml:space="preserve"> rule &amp; more</w:t></w:r></w:p>
            <w:p><w:r><w:t>f(g(x))&#8242;</w:t><w:tab/><w:t>done</w:t></w:r></w:p>
        </w:body></w:document>"#;
        assert_eq!(xml_text(xml), "Chain rule & more\nf(g(x))\u{2032}\tdone\n");
    }

    #[test]
    fn word_and_slides_give_their_text_in_order() {
        let dir = TempDir::new().unwrap();
        let word = office_file(
            &dir,
            "notes.docx",
            &[("word/document.xml", "<d><p><t>Gradient descent</t></p></d>")],
        );
        assert_eq!(check(&word), Ok(Kind::Word));
        assert_eq!(
            text_version(&word, Kind::Word).unwrap().unwrap(),
            "Gradient descent"
        );

        let slides = office_file(
            &dir,
            "lecture.pptx",
            &[
                ("ppt/slides/slide10.xml", "<s><p><t>Ten</t></p></s>"),
                ("ppt/slides/slide2.xml", "<s><p><t>Two</t></p></s>"),
                (
                    "ppt/slides/_rels/slide2.xml.rels",
                    r#"<Relationships><Relationship Id="r1" Target="../notesSlides/notesSlide7.xml"/></Relationships>"#,
                ),
                (
                    "ppt/notesSlides/notesSlide7.xml",
                    "<n><p><t>Say this</t></p></n>",
                ),
            ],
        );
        assert_eq!(
            text_version(&slides, Kind::PowerPoint).unwrap().unwrap(),
            "## Slide 2\n\nTwo\n\nSpeaker notes:\n\nSay this\n\n## Slide 10\n\nTen"
        );
    }

    #[test]
    fn only_readable_files_can_be_attached() {
        let dir = TempDir::new().unwrap();
        let write = |name: &str, bytes: &[u8]| {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        assert_eq!(check(&write("a.md", b"# Notes")), Ok(Kind::Text));
        assert_eq!(check(&write("b.PNG", b"\x89PNG")), Ok(Kind::Image));
        assert!(check(&write("c.bin", b"\0\x01\xff")).is_err());
        assert_eq!(
            check(&write("d.doc", b"old")),
            Err("save it as .docx first".into())
        );
        assert_eq!(check(dir.path()), Err("folders can't be attached".into()));
        assert!(text_version(&write("e.docx", b"not a zip"), Kind::Word).is_err());
        assert_eq!(
            text_version(&write("f.txt", b"hi"), Kind::Text).unwrap(),
            None
        );
    }
}
