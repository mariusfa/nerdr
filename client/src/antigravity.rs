//! What Antigravity CLI (`agy`) writes on disk: the conversation index in
//! `~/.gemini/antigravity-cli/history.jsonl` and transcripts in
//! `~/.gemini/antigravity/brain/<id>/.system_generated/logs/transcript.jsonl`.
//!
//! Missing or unknown fields never produce an error; only valid entries with
//! existing workspace folders are returned.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::claude_code::Conversation;
use crate::id::ConversationId;
use crate::terminal::AgentKind;
use crate::time::Timestamp;

const TAIL: u64 = 256 * 1024;
const CLI_DIR_ENV: &str = "AGY_CLI_DIR";
const BRAIN_DIR_ENV: &str = "AGY_BRAIN_DIR";

#[derive(Deserialize)]
struct HistoryEntry {
    #[serde(alias = "conversationId", alias = "conversation_id", alias = "id")]
    conversation_id: Option<String>,
    #[serde(alias = "workspace", alias = "cwd", alias = "project")]
    workspace: Option<PathBuf>,
    #[serde(alias = "display", alias = "title", alias = "lastPrompt")]
    display: Option<String>,
    #[serde(default)]
    timestamp: Option<serde_json::Value>,
}

/// The folders where Antigravity CLI keeps its conversation index and transcripts.
#[derive(Clone, Debug)]
pub struct Antigravity {
    cli_dir: PathBuf,
    brain_dir: PathBuf,
}

impl Antigravity {
    pub fn from_env() -> Antigravity {
        let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
        let cli_dir = std::env::var(CLI_DIR_ENV)
            .map(PathBuf::from)
            .unwrap_or_else(|_| home.join(".gemini/antigravity-cli"));
        let brain_dir = std::env::var(BRAIN_DIR_ENV)
            .map(PathBuf::from)
            .unwrap_or_else(|_| home.join(".gemini/antigravity/brain"));
        Antigravity::at(cli_dir, brain_dir)
    }

    pub fn at(cli_dir: impl Into<PathBuf>, brain_dir: impl Into<PathBuf>) -> Antigravity {
        Antigravity { cli_dir: cli_dir.into(), brain_dir: brain_dir.into() }
    }

    fn history_file(&self) -> PathBuf {
        self.cli_dir.join("history.jsonl")
    }

    fn all_conversations(&self) -> Vec<Conversation> {
        let Ok(text) = fs::read_to_string(self.history_file()) else {
            return Vec::new();
        };
        let mut by_id: HashMap<ConversationId, Conversation> = HashMap::new();
        for line in text.lines() {
            let Ok(entry) = serde_json::from_str::<HistoryEntry>(line) else { continue };
            let Some(id) = entry.conversation_id.as_deref().and_then(ConversationId::parse) else { continue };
            let Some(folder) = entry.workspace.filter(|p| p.is_dir()) else { continue };
            let Some(title) = entry
                .display
                .and_then(|d| d.lines().map(str::trim).find(|l| !l.is_empty()).map(str::to_string))
            else {
                continue;
            };
            let changed = entry.timestamp.as_ref().and_then(parse_timestamp).unwrap_or_default();
            let replace = by_id.get(&id).is_none_or(|old| changed >= old.changed);
            if replace {
                by_id.insert(
                    id.clone(),
                    Conversation { id, agent: AgentKind::Antigravity, folder, title, changed },
                );
            }
        }
        let mut list: Vec<Conversation> = by_id.into_values().collect();
        list.sort_by_key(|c| Reverse(c.changed));
        list
    }

    /// The `count` most recently changed Antigravity conversations, newest first,
    /// without those in `except`.
    pub fn recent(&self, count: usize, except: &HashSet<ConversationId>) -> Vec<Conversation> {
        self.all_conversations()
            .into_iter()
            .filter(|c| !except.contains(&c.id))
            .take(count)
            .collect()
    }

    /// The Antigravity conversation with `id`, however old it is.
    pub fn find(&self, id: &ConversationId) -> Option<Conversation> {
        self.all_conversations().into_iter().find(|c| &c.id == id)
    }

    /// The transcript file for `id`, if it exists.
    pub fn transcript(&self, id: &ConversationId) -> Option<PathBuf> {
        let path = self.brain_dir.join(id.as_str()).join(".system_generated/logs/transcript.jsonl");
        path.is_file().then_some(path)
    }

    /// Workspace folders Antigravity CLI has run in, most recently used first.
    pub fn used_folders(&self) -> Vec<PathBuf> {
        let mut seen = HashSet::new();
        self.all_conversations()
            .into_iter()
            .map(|c| c.folder)
            .filter(|f| seen.insert(f.clone()))
            .collect()
    }
}

/// The first line of the last assistant reply in an Antigravity transcript,
/// without markdown markers.
pub fn last_reply(transcript: &Path) -> Option<String> {
    let text = tail(transcript)?;
    let reply = text.lines().rev().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).find_map(|v| {
        let role = v["role"].as_str().or_else(|| v["type"].as_str()).unwrap_or_default();
        if !matches!(role, "assistant" | "model") {
            return None;
        }
        if let Some(s) = v["text"].as_str().or_else(|| v["content"].as_str()) {
            return Some(s.to_string());
        }
        v["message"]["content"]
            .as_array()
            .or_else(|| v["content"].as_array())?
            .iter()
            .rev()
            .find_map(|c| c["text"].as_str().map(str::to_string))
    })?;
    reply.lines().map(without_markdown).find(|l| !l.is_empty())
}

fn parse_timestamp(v: &serde_json::Value) -> Option<Timestamp> {
    let n = v.as_u64()?;
    // Seconds vs milliseconds: anything below year 2001 in ms is treated as seconds.
    let ms = if n < 1_000_000_000_000 { n.saturating_mul(1000) } else { n };
    Some(Timestamp::from_millis(ms))
}

fn tail(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    let from = length.saturating_sub(TAIL);
    file.seek(SeekFrom::Start(from)).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    Some(if from > 0 { text.split_once('\n').map_or("", |(_, r)| r).to_string() } else { text.into_owned() })
}

fn without_markdown(line: &str) -> String {
    let line = line.trim().trim_start_matches('#').trim_start();
    let line = ["- ", "* ", "> "].iter().find_map(|p| line.strip_prefix(p)).unwrap_or(line);
    line.replace("**", "").replace('`', "").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nerdr-agy-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn id(s: &str) -> ConversationId {
        ConversationId::parse(s).unwrap()
    }

    #[test]
    fn history_deduplicates_sorts_newest_first_and_skips_missing_folders() {
        let dir = temp("history");
        let a = dir.join("proj-a");
        let b = dir.join("proj-b");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        let gone = dir.join("gone");
        let lines = [
            format!(r#"{{"conversationId":"conv-1","workspace":"{}","display":"First","timestamp":1700000000000}}"#, a.display()),
            format!(r#"{{"conversationId":"conv-1","workspace":"{}","display":"Updated\nsecond line","timestamp":1700000020000}}"#, a.display()),
            format!(r#"{{"conversationId":"conv-2","workspace":"{}","display":"Other","timestamp":1700000010000}}"#, b.display()),
            format!(r#"{{"conversationId":"conv-3","workspace":"{}","display":"Gone","timestamp":1700000030000}}"#, gone.display()),
            "not json".to_string(),
        ];
        fs::write(dir.join("history.jsonl"), lines.join("\n")).unwrap();

        let agy = Antigravity::at(&dir, dir.join("brain"));
        let recent = agy.recent(10, &HashSet::new());
        assert_eq!(recent.len(), 2);
        assert_eq!((recent[0].id.as_str(), recent[0].title.as_str(), recent[0].agent), ("conv-1", "Updated", AgentKind::Antigravity));
        assert_eq!((recent[1].id.as_str(), recent[1].title.as_str()), ("conv-2", "Other"));
        assert_eq!(agy.recent(10, &HashSet::from([id("conv-1")])).len(), 1);
        assert_eq!(agy.find(&id("conv-2")).map(|c| c.folder), Some(b.clone()));
        assert_eq!(agy.used_folders(), [a, b]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn transcript_and_last_reply_find_latest_assistant_text() {
        let dir = temp("transcript");
        let logs = dir.join("brain/conv-1/.system_generated/logs");
        fs::create_dir_all(&logs).unwrap();
        let path = logs.join("transcript.jsonl");
        let lines = [
            r#"{"role":"user","text":"fiks dette"}"#,
            r#"{"role":"model","text":"\n## **Ferdig**: `cargo test` er grønn\nMer tekst"}"#,
            r#"{"role":"user","text":"takk"}"#,
        ];
        fs::write(&path, lines.join("\n")).unwrap();

        let agy = Antigravity::at(&dir, dir.join("brain"));
        assert_eq!(agy.transcript(&id("conv-1")), Some(path.clone()));
        assert_eq!(agy.transcript(&id("conv-2")), None);
        assert_eq!(last_reply(&path).as_deref(), Some("Ferdig: cargo test er grønn"));
        fs::remove_dir_all(dir).unwrap();
    }
}
