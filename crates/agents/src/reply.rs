//! Sends one message to an agent and reads its answer while it's written.
//!
//! Every turn starts the agent fresh and leaves nothing behind: the conversation lives in
//! LearnShell's data, so it can move between computers and agents. The agent may only read the
//! files in its folder, or also write there and search the web when it researches, and gets none
//! of the owner's own instructions, hooks or plugins.

use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::atomic::{AtomicU64, Ordering},
};

use serde::Serialize;
use serde_json::Value;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::Command,
};

use crate::{
    Agent, hide_console_window,
    usage::{self, Week},
};

/// One message to an agent, with everything it should know.
pub struct Turn<'a> {
    pub agent: Agent,
    /// A model the agent knows, like `opus` or `gpt-6.2-sol`.
    pub model: &'a str,
    /// Who the agent is here and how it answers.
    pub instructions: &'a str,
    /// The conversation so far and the new message.
    pub prompt: &'a str,
    /// The chat's own folder to start the agent in: the learner's attached files and nothing else.
    pub folder: &'a Path,
    /// Images that came with the new message. Claude Code opens them from the folder itself;
    /// Codex gets them with the message.
    pub images: &'a [PathBuf],
    /// Whether the agent may search the web and write files in its folder. Otherwise it only
    /// reads.
    pub research: bool,
}

/// The agent's whole answer to one message.
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    pub text: String,
    /// How many tokens the turn held at its end: everything the agent read and wrote. It grows with
    /// the chat, since every message sends the conversation along.
    pub tokens: Option<u64>,
    /// How much of the week's limit is used, if the agent said.
    pub week: Option<Week>,
}

/// A model to pick under the chat box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Model {
    /// What the agent's `--model` takes.
    pub id: String,
    pub name: String,
}

/// Sends `turn` and calls `on_text` with each piece of the answer as it arrives. Returns the whole
/// answer with what it cost, or a message that says what went wrong.
///
/// # Errors
/// If the agent isn't installed, can't start, or answers with an error, for example because it
/// isn't signed in.
pub async fn reply(turn: &Turn<'_>, mut on_text: impl FnMut(&str)) -> Result<Reply, String> {
    let name = turn.agent.name();
    let program =
        which::which(turn.agent.program()).map_err(|_| format!("{name} isn't installed"))?;
    // A chat gets its folder with its first file, so it may not have one yet.
    tokio::fs::create_dir_all(turn.folder)
        .await
        .map_err(|error| format!("{name}: couldn't prepare its folder: {error}"))?;
    let mut command = Command::new(program);
    let (prompt, instructions_file) = match turn.agent {
        Agent::ClaudeCode => {
            // A file, because a long text with line breaks can't go through a `.cmd` launcher.
            let file = instructions_file();
            tokio::fs::write(&file, turn.instructions)
                .await
                .map_err(|error| format!("couldn't prepare the message: {error}"))?;
            command.args(claude_args(turn.model, &file, turn.research));
            (turn.prompt.to_owned(), Some(file))
        }
        Agent::Codex => {
            // Codex takes extra instructions only on its command line, which a `.cmd` launcher
            // limits to 8191 characters, so they go first in the message instead.
            command.args(codex_args(turn.model, turn.images, turn.research));
            let prompt = format!(
                "<learnshell_instructions>
{}
</learnshell_instructions>

{}",
                turn.instructions, turn.prompt
            );
            (prompt, None)
        }
    };

    let answer = run(command, turn.folder, &prompt, turn.agent, &mut on_text).await;
    if let Some(file) = instructions_file {
        let _ = tokio::fs::remove_file(file).await;
    }
    answer.map_err(|error| format!("{name}: {error}"))
}

async fn run(
    mut command: Command,
    folder: &Path,
    prompt: &str,
    agent: Agent,
    on_text: &mut impl FnMut(&str),
) -> Result<Reply, String> {
    command
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // Closing the app or the chat stops the agent too.
        .kill_on_drop(true);
    hide_console_window(command.as_std_mut());
    let mut child = command
        .spawn()
        .map_err(|error| format!("couldn't start: {error}"))?;

    let mut stdin = child.stdin.take().ok_or("couldn't send the message")?;
    stdin
        .write_all(prompt.as_bytes())
        .await
        .map_err(|error| format!("couldn't send the message: {error}"))?;
    drop(stdin);

    // Read the error output alongside, so a full pipe can't stall the agent.
    let mut stderr = child.stderr.take().ok_or("couldn't read the answer")?;
    let errors = tokio::spawn(async move {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text).await;
        text
    });

    let stdout = child.stdout.take().ok_or("couldn't read the answer")?;
    let mut lines = BufReader::new(stdout).lines();
    let mut answer = Answer::new(agent);
    while let Some(line) = lines
        .next_line()
        .await
        .map_err(|error| format!("couldn't read the answer: {error}"))?
    {
        if let Some(text) = answer.read(&line) {
            on_text(&text);
        }
    }
    let _ = child.wait().await;
    let errors = errors.await.unwrap_or_default();
    answer.finish(&errors)
}

fn claude_args(model: &str, instructions: &Path, research: bool) -> Vec<String> {
    let mut args: Vec<String> = [
        "--print",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        // No CLAUDE.md, skills, plugins, hooks or MCP servers of the owner's: only LearnShell's
        // instructions. Sign-in works as usual.
        "--safe-mode",
        "--strict-mcp-config",
        "--disable-slash-commands",
        "--no-session-persistence",
        "--model",
        model,
        "--system-prompt-file",
    ]
    .map(str::to_owned)
    .into();
    args.push(instructions.display().to_string());
    // Only in the chat's folder: Claude Code refuses anything outside it, writing included.
    if research {
        args.extend(
            [
                "--tools",
                "Read,Write,Edit,Glob,Grep,WebSearch,WebFetch",
                "--allowedTools",
                "WebSearch,WebFetch",
                "--permission-mode",
                "acceptEdits",
            ]
            .map(str::to_owned),
        );
    } else {
        args.extend(["--tools", "Read"].map(str::to_owned));
    }
    args
}

fn codex_args(model: &str, images: &[PathBuf], research: bool) -> Vec<String> {
    let mut args: Vec<String> = [
        "exec",
        "--json",
        "--ephemeral",
        "--skip-git-repo-check",
        "-c",
        "approval_policy=never",
        "--model",
        model,
    ]
    .map(str::to_owned)
    .into();
    // Writing stays inside the chat's folder.
    if research {
        args.extend(["--sandbox", "workspace-write", "-c", "web_search=live"].map(str::to_owned));
    } else {
        args.extend(["--sandbox", "read-only"].map(str::to_owned));
    }
    // `--image=` keeps the message's `-` from being read as one more image.
    args.extend(
        images
            .iter()
            .map(|image| format!("--image={}", image.display())),
    );
    // The message comes on standard input.
    args.push("-".into());
    args
}

/// A file no other turn running at the same time uses, outside the chat's folder so it holds only
/// the learner's files.
fn instructions_file() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "learnshell-instructions-{}-{n}.md",
        std::process::id()
    ))
}

/// Builds the answer from the agent's JSON lines.
struct Answer {
    agent: Agent,
    text: String,
    /// Claude Code's final word: the answer, or why there is none.
    result: Option<Result<String, String>>,
    /// Why Codex stopped, if it failed.
    failure: Option<String>,
    tokens: Option<u64>,
    week: Option<Week>,
}

impl Answer {
    fn new(agent: Agent) -> Self {
        Self {
            agent,
            text: String::new(),
            result: None,
            failure: None,
            tokens: None,
            week: None,
        }
    }

    /// Reads one line and returns the new text it adds to the answer, if any.
    fn read(&mut self, line: &str) -> Option<String> {
        let event: Value = serde_json::from_str(line).ok()?;
        let new = match self.agent {
            Agent::ClaudeCode => self.read_claude(&event),
            Agent::Codex => self.read_codex(&event),
        }?;
        self.text.push_str(&new);
        Some(new)
    }

    fn read_claude(&mut self, event: &Value) -> Option<String> {
        match event["type"].as_str()? {
            "stream_event" => {
                let event = &event["event"];
                match event["type"].as_str()? {
                    // A second block of text starts a new paragraph.
                    "content_block_start"
                        if event["content_block"]["type"] == "text" && !self.text.is_empty() =>
                    {
                        Some("\n\n".to_owned())
                    }
                    "content_block_delta" if event["delta"]["type"] == "text_delta" => {
                        event["delta"]["text"].as_str().map(str::to_owned)
                    }
                    _ => None,
                }
            }
            "rate_limit_event" => {
                self.week = usage::claude_week(event).or(self.week);
                None
            }
            "result" => {
                self.tokens = claude_tokens(&event["usage"]);
                let text = event["result"].as_str().unwrap_or_default().to_owned();
                self.result = Some(if event["is_error"] == true {
                    Err(if text.is_empty() {
                        "it stopped with an error".to_owned()
                    } else {
                        text
                    })
                } else {
                    Ok(text)
                });
                None
            }
            _ => None,
        }
    }

    fn read_codex(&mut self, event: &Value) -> Option<String> {
        match event["type"].as_str()? {
            "item.completed" if event["item"]["type"] == "agent_message" => {
                let text = event["item"]["text"].as_str()?;
                Some(if self.text.is_empty() {
                    text.to_owned()
                } else {
                    format!("\n\n{text}")
                })
            }
            "turn.completed" => {
                let usage = &event["usage"];
                self.tokens = Some(
                    usage["input_tokens"].as_u64().unwrap_or(0)
                        + usage["output_tokens"].as_u64().unwrap_or(0),
                );
                None
            }
            "turn.failed" => {
                self.failure = event["error"]["message"].as_str().map(str::to_owned);
                None
            }
            "error" => {
                self.failure = event["message"].as_str().map(str::to_owned);
                None
            }
            _ => None,
        }
    }

    /// The whole answer once the agent has stopped. `errors` is what it wrote to its error output.
    fn finish(self, errors: &str) -> Result<Reply, String> {
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        let answer = match self.result {
            Some(Ok(text)) if !text.trim().is_empty() => Ok(text),
            Some(Err(error)) => Err(error),
            _ if !self.text.trim().is_empty() => Ok(self.text),
            _ => Err(last_lines(errors).unwrap_or_else(|| "it stopped without an answer".into())),
        };
        answer.map(|text| Reply {
            text: text.trim().to_owned(),
            tokens: self.tokens,
            week: self.week,
        })
    }
}

/// Claude Code's tokens at the end of a turn: its last request, which held everything before it.
fn claude_tokens(usage: &Value) -> Option<u64> {
    let last = usage["iterations"]
        .as_array()
        .and_then(|iterations| iterations.last())
        .unwrap_or(usage);
    let tokens = [
        "input_tokens",
        "cache_creation_input_tokens",
        "cache_read_input_tokens",
        "output_tokens",
    ]
    .map(|key| last[key].as_u64().unwrap_or(0))
    .iter()
    .sum();
    (tokens > 0).then_some(tokens)
}

/// The end of an error output, which usually says what went wrong.
fn last_lines(errors: &str) -> Option<String> {
    let lines: Vec<&str> = errors
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let tail = lines[lines.len().saturating_sub(3)..].join(" ");
    (!tail.is_empty()).then(|| tail.chars().take(500).collect())
}

/// The models to offer for `agent`. Claude Code takes short names that always mean the newest
/// version; Codex lists its own.
///
/// # Errors
/// If Codex isn't installed or can't list its models.
pub async fn models(agent: Agent) -> Result<Vec<Model>, String> {
    match agent {
        Agent::ClaudeCode => Ok([
            ("fable", "Fable"),
            ("opus", "Opus"),
            ("sonnet", "Sonnet"),
            ("haiku", "Haiku"),
        ]
        .map(|(id, name)| Model {
            id: id.to_owned(),
            name: name.to_owned(),
        })
        .into()),
        Agent::Codex => {
            let program = which::which(agent.program())
                .map_err(|_| format!("{} isn't installed", agent.name()))?;
            let mut command = Command::new(program);
            command.args(["debug", "models"]).kill_on_drop(true);
            hide_console_window(command.as_std_mut());
            let output = command
                .output()
                .await
                .map_err(|error| format!("couldn't ask Codex for its models: {error}"))?;
            codex_models(&String::from_utf8_lossy(&output.stdout))
                .ok_or_else(|| "Codex didn't list its models".into())
        }
    }
}

/// The models Codex shows in its own picker, in its order.
fn codex_models(catalog: &str) -> Option<Vec<Model>> {
    let catalog: Value = serde_json::from_str(catalog).ok()?;
    let mut listed: Vec<&Value> = catalog["models"]
        .as_array()?
        .iter()
        .filter(|model| model["visibility"] == "list")
        .collect();
    listed.sort_by_key(|model| model["priority"].as_i64().unwrap_or(i64::MAX));
    let models: Vec<Model> = listed
        .into_iter()
        .filter_map(|model| {
            let id = model["slug"].as_str()?;
            Some(Model {
                id: id.to_owned(),
                name: model["display_name"].as_str().unwrap_or(id).to_owned(),
            })
        })
        .collect();
    (!models.is_empty()).then_some(models)
}

#[cfg(test)]
mod tests {
    use super::{Agent, Answer, codex_models};

    fn read_all(agent: Agent, lines: &[&str]) -> (Vec<String>, Answer) {
        let mut answer = Answer::new(agent);
        let pieces = lines.iter().filter_map(|line| answer.read(line)).collect();
        (pieces, answer)
    }

    #[test]
    fn claude_code_streams_text_and_skips_thinking() {
        let (pieces, answer) = read_all(
            Agent::ClaudeCode,
            &[
                r#"{"type":"system","subtype":"init","session_id":"s"}"#,
                r#"{"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"thinking"}}}"#,
                r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"hmm"}}}"#,
                r#"{"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"text"}}}"#,
                r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Hi"}}}"#,
                r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":" there"}}}"#,
                r#"{"type":"rate_limit_event","rate_limit_info":{"unifiedWindows":{"seven_day":{"utilization":0.44,"resetsAt":7}}}}"#,
                r#"{"type":"result","subtype":"success","is_error":false,"result":"Hi there","usage":{"input_tokens":2,"cache_read_input_tokens":9000,"output_tokens":50,"iterations":[{"input_tokens":1,"cache_read_input_tokens":4000,"output_tokens":20},{"input_tokens":1,"cache_read_input_tokens":5000,"cache_creation_input_tokens":100,"output_tokens":30}]}}"#,
            ],
        );
        assert_eq!(pieces, ["Hi", " there"]);
        let reply = answer.finish("").unwrap();
        assert_eq!(reply.text, "Hi there");
        assert_eq!(
            reply.tokens,
            Some(5131),
            "the last request held the whole turn"
        );
        assert_eq!(reply.week.unwrap().resets_at, Some(7));
    }

    #[test]
    fn claude_code_errors_come_through() {
        let (_, answer) = read_all(
            Agent::ClaudeCode,
            &[r#"{"type":"result","is_error":true,"result":"Not logged in · Please run /login"}"#],
        );
        assert_eq!(
            answer.finish("").unwrap_err(),
            "Not logged in · Please run /login"
        );
    }

    #[test]
    fn codex_sends_whole_messages_and_reports_failures() {
        let (pieces, answer) = read_all(
            Agent::Codex,
            &[
                r#"{"type":"thread.started","thread_id":"t"}"#,
                r#"{"type":"item.completed","item":{"type":"error","message":"a tool is off"}}"#,
                r#"{"type":"item.completed","item":{"type":"agent_message","text":"First."}}"#,
                r#"{"type":"item.completed","item":{"type":"agent_message","text":"Second."}}"#,
                r#"{"type":"turn.completed","usage":{"input_tokens":18656,"cached_input_tokens":8576,"output_tokens":6}}"#,
            ],
        );
        assert_eq!(pieces, ["First.", "\n\nSecond."]);
        let reply = answer.finish("WARNING: noise").unwrap();
        assert_eq!(reply.text, "First.\n\nSecond.");
        assert_eq!(reply.tokens, Some(18_662));

        let (_, failed) = read_all(
            Agent::Codex,
            &[r#"{"type":"turn.failed","error":{"message":"usage limit reached"}}"#],
        );
        assert_eq!(failed.finish("").unwrap_err(), "usage limit reached");
    }

    #[test]
    fn no_answer_shows_the_end_of_the_error_output() {
        let (_, answer) = read_all(Agent::Codex, &[]);
        assert_eq!(
            answer
                .finish("starting\n\nerror: not signed in\n")
                .unwrap_err(),
            "starting error: not signed in"
        );
        let (_, silent) = read_all(Agent::ClaudeCode, &[]);
        assert_eq!(
            silent.finish("").unwrap_err(),
            "it stopped without an answer"
        );
    }

    #[test]
    fn codex_models_keep_codex_order_and_skip_hidden_ones() {
        let models = codex_models(
            r#"{"models":[
                {"slug":"b","display_name":"B","visibility":"list","priority":2},
                {"slug":"hidden","display_name":"H","visibility":"hide","priority":0},
                {"slug":"a","display_name":"A","visibility":"list","priority":1}
            ]}"#,
        )
        .unwrap();
        let ids: Vec<&str> = models.iter().map(|model| model.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(codex_models("not json"), None);
    }
}
