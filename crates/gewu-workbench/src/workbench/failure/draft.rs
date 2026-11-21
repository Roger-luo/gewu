//! The issue body a failed review files, built from what the workbench
//! knows about it. Nothing here reads files or calls GitHub.

use std::path::PathBuf;

use gewu_agent::{EventKind, Preset};
use gewu_github::Slug;
use gewu_review::GEWU_REPOSITORY;

use super::{FailureReport, redaction::Redaction};
use crate::{LogEvent, Source, prompts::headline, task::TaskRecord};

/// The most log events a report carries, newest last.
const EVENTS: usize = 40;
/// The longest a log event's text may be before it is cut.
const EVENT_CHARS: usize = 400;

/// Everything a report is built from.
pub(super) struct Failure {
    pub(super) record: TaskRecord,
    pub(super) events: Vec<LogEvent>,
    /// `.gewu/harness/state.json`, if the harness started.
    pub(super) harness: Option<String>,
    pub(super) repository_path: PathBuf,
    pub(super) remote_url: Option<String>,
    /// The repository on GitHub, when GitHub says it is public.
    pub(super) public: Option<Slug>,
    /// The reviewer's home directory, written as `~`.
    pub(super) home: Option<PathBuf>,
}

impl Failure {
    pub(super) fn report(&self) -> FailureReport {
        let redact = Redaction::of(self);
        let message = redact.apply(
            self.record
                .message
                .as_deref()
                .unwrap_or("The review failed without a message."),
        );
        let mut body = format!(
            "A review failed in Gewu {version} on {os} ({arch}). The reviewer read this report \
             in the app before sending it.\n\n",
            version = env!("CARGO_PKG_VERSION"),
            os = std::env::consts::OS,
            arch = std::env::consts::ARCH,
        );
        body.push_str(&format!("- **Repository:** {}\n", self.repository()));
        body.push_str(&format!("- **Reviewing:** {}\n", self.source()));
        body.push_str(&format!("- **Agent:** {}\n", self.agent()));
        body.push_str(&format!(
            "- **Stage:** {}\n",
            self.record.stage.as_deref().map_or_else(
                || "before the harness started".to_owned(),
                |s| format!("`{s}`")
            )
        ));
        body.push_str(&format!(
            "- **Preparation:** version {}\n",
            self.record.prepared
        ));
        if self.public.is_none() {
            body.push_str(
                "\nThe repository is private, or Gewu could not confirm it is public, so its \
                 name, the review's title, and what the agent read and wrote are left out. \
                 Status and error lines remain.\n",
            );
        }
        body.push_str("\n### Error\n\n");
        for line in message.lines() {
            body.push_str(&format!("> {line}\n"));
        }
        if let Some(harness) = &self.harness {
            body.push_str("\n### Harness state\n\n");
            body.push_str(&fenced("json", redact.apply(harness).trim_end()));
        }
        let events = self.events();
        if !events.is_empty() {
            body.push_str(&format!("\n### Last {} log events\n\n", events.len()));
            let lines: Vec<String> = events
                .iter()
                .map(|event| {
                    format!(
                        "[{}] {}",
                        kind(&event.kind),
                        cut(&redact.apply(&event.text))
                    )
                })
                .collect();
            body.push_str(&fenced("text", &lines.join("\n")));
        }
        FailureReport {
            repository: GEWU_REPOSITORY.to_owned(),
            title: format!("Failed review: {}", headline(&message)),
            body,
            public: self.public.is_some(),
        }
    }

    /// The newest events a report may carry: every kind for a public
    /// repository, only Gewu's own status and errors otherwise.
    fn events(&self) -> Vec<&LogEvent> {
        let shown: Vec<&LogEvent> = self
            .events
            .iter()
            .filter(|event| {
                self.public.is_some()
                    || matches!(
                        event.kind,
                        EventKind::Status | EventKind::Error | EventKind::Denied
                    )
            })
            .collect();
        shown[shown.len().saturating_sub(EVENTS)..].to_vec()
    }

    fn repository(&self) -> String {
        self.public.as_ref().map_or_else(
            || "not named".to_owned(),
            |slug| format!("[{slug}](https://github.com/{slug})"),
        )
    }

    fn source(&self) -> String {
        let Some(slug) = &self.public else {
            return match self.record.source {
                Source::PullRequest { .. } => "a pull request",
                Source::CommitRange { .. } => "a commit range",
                Source::WorkingTree { .. } => "uncommitted changes",
                Source::Directory { .. } => "a directory",
            }
            .to_owned();
        };
        match &self.record.source {
            Source::PullRequest { number, .. } => {
                format!("pull request [{slug}#{number}](https://github.com/{slug}/pull/{number})")
            }
            Source::CommitRange { base, head } => format!("commits `{base}..{head}`"),
            Source::WorkingTree { base } => format!("uncommitted changes against `{base}`"),
            Source::Directory { path, reference } => format!("`/{path}` at `{reference}`"),
        }
    }

    /// The preset, never a custom command: one may hold keys.
    fn agent(&self) -> String {
        let id = &self.record.agent.preset_id;
        if id == "custom" {
            return "a custom command (not included)".to_owned();
        }
        Preset::find(id).map_or_else(
            || format!("`{id}`"),
            |preset| format!("{} (`{id}`)", preset.label),
        )
    }
}

fn kind(kind: &EventKind) -> &'static str {
    match kind {
        EventKind::Output => "output",
        EventKind::Tool => "tool",
        EventKind::Status => "status",
        EventKind::Denied => "denied",
        EventKind::Error => "error",
    }
}

/// One line of at most [`EVENT_CHARS`].
fn cut(text: &str) -> String {
    let line = text.replace('\n', " ⏎ ");
    if line.chars().count() <= EVENT_CHARS {
        return line;
    }
    let kept: String = line.chars().take(EVENT_CHARS).collect();
    format!("{kept}…")
}

/// `text` in a code fence longer than any run of backticks inside it.
fn fenced(language: &str, text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}{language}\n{text}\n{fence}\n")
}
