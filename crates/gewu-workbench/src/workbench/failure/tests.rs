use std::path::PathBuf;

use gewu_agent::EventKind;
use gewu_github::Slug;

use super::draft::Failure;
use crate::{AgentChoice, LogEvent, Source, TaskStatus, task::TaskRecord};

fn event(seq: usize, kind: EventKind, text: &str) -> LogEvent {
    LogEvent {
        seq,
        at: 0,
        kind,
        text: text.to_owned(),
    }
}

/// A pull-request review of `acme/secret` that failed while investigating.
fn failure(public: bool) -> Failure {
    let root = PathBuf::from("/Users/ada/.gewu/tasks/task-1/checkout");
    Failure {
        record: TaskRecord {
            id: "task-1".into(),
            repository_id: "repo-1".into(),
            title: "#12 feat(vault): rotate keys".into(),
            titled: false,
            source: Source::PullRequest {
                number: 12,
                remote: "origin".into(),
            },
            agent: AgentChoice {
                preset_id: "cursor".into(),
                command: None,
            },
            status: TaskStatus::Failed,
            stage: Some("investigate".into()),
            message: Some(format!(
                "The agent changed files outside .gewu/. Inspect them with `git status` in {} \
                 before continuing.",
                root.display()
            )),
            root: Some(root),
            isolated: true,
            prepared: 3,
            created_at: 0,
            updated_at: 0,
        },
        events: vec![
            event(
                0,
                EventKind::Status,
                "Preparing #12 feat(vault): rotate keys",
            ),
            event(
                1,
                EventKind::Tool,
                "Read /Users/ada/Code/secret/src/vault.rs",
            ),
            event(2, EventKind::Output, "The key is `let KEY = 42;`"),
            event(3, EventKind::Denied, "git push from /Users/ada/Code/secret"),
            event(
                4,
                EventKind::Error,
                "Fetching git@github.com:acme/secret.git failed",
            ),
        ],
        harness: Some("{\n  \"stage\": \"investigate\"\n}\n".into()),
        repository_path: PathBuf::from("/Users/ada/Code/secret"),
        remote_url: Some("git@github.com:acme/secret.git".into()),
        public: public.then(|| Slug::parse("acme/secret").expect("slug")),
        home: Some(PathBuf::from("/Users/ada")),
    }
}

#[test]
fn a_public_repository_is_named_with_the_whole_log() {
    let report = failure(true).report();
    assert!(report.public);
    assert_eq!(report.repository, "Roger-luo/gewu");
    assert!(
        report
            .title
            .starts_with("Failed review: The agent changed files"),
        "{}",
        report.title
    );
    let body = &report.body;
    assert!(body.contains("[acme/secret#12](https://github.com/acme/secret/pull/12)"));
    assert!(body.contains("Cursor Agent (`cursor`)"));
    assert!(body.contains("- **Stage:** `investigate`"));
    assert!(body.contains("`git status` in <checkout> before"), "{body}");
    assert!(body.contains("[tool] Read ~/Code/secret/src/vault.rs"));
    assert!(body.contains("[output] The key is"));
    assert!(body.contains("\"stage\": \"investigate\""));
    assert!(!body.contains("/Users/ada"), "{body}");
}

#[test]
fn a_private_repository_leaves_out_its_identity_and_the_agents_words() {
    let report = failure(false).report();
    assert!(!report.public);
    let body = &report.body;
    for secret in ["acme/secret", "vault", "KEY = 42", "/Users/ada", "#12"] {
        assert!(!body.contains(secret), "{secret} leaked:\n{body}");
        assert!(
            !report.title.contains(secret),
            "{secret} leaked: {}",
            report.title
        );
    }
    assert!(body.contains("- **Repository:** not named"));
    assert!(body.contains("- **Reviewing:** a pull request"));
    assert!(body.contains("[status] Preparing <title>"));
    assert!(body.contains("[denied] git push from <repository>"));
    assert!(body.contains("[error] Fetching <remote> failed"));
    assert!(!body.contains("[tool]") && !body.contains("[output]"));
    assert!(body.contains("left out"));
}

#[test]
fn a_custom_command_is_never_sent() {
    let mut failure = failure(true);
    failure.record.agent = AgentChoice {
        preset_id: "custom".into(),
        command: Some("env API_KEY=sk-123 my-agent".into()),
    };
    let body = failure.report().body;
    assert!(body.contains("a custom command (not included)"));
    assert!(!body.contains("sk-123"));
}

#[test]
fn a_long_log_keeps_its_newest_events_and_cuts_long_lines() {
    let mut failure = failure(true);
    failure.events = (0..100)
        .map(|seq| {
            event(
                seq,
                EventKind::Status,
                &format!("step {seq} {}", "x".repeat(500)),
            )
        })
        .collect();
    let body = failure.report().body;
    assert!(body.contains("### Last 40 log events"));
    assert!(body.contains("[status] step 99 "));
    assert!(!body.contains("[status] step 59 "));
    assert!(body.contains("x…"));
}

#[test]
fn backticks_in_the_log_cannot_close_its_fence() {
    let mut failure = failure(true);
    failure.events = vec![event(0, EventKind::Output, "```rust\nfn main() {}\n```")];
    let body = failure.report().body;
    assert!(body.contains("````text\n"), "{body}");
}
