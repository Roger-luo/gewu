//! Reporting a failed review to Gewu's maintainers, through a real failed
//! task and a recording GitHub that sends nothing.

mod support;

use gewu::workbench::{GitHub, Recorder, Source, TaskStatus};
use support::{Fixture, none, range};

/// A failed review of a repository whose `origin` is `acme/demo` on GitHub.
fn failed() -> (Fixture, String) {
    let fixture = Fixture::new();
    fixture.git(&[
        "remote",
        "add",
        "origin",
        "https://github.com/acme/demo.git",
    ]);
    let source = Source::Directory {
        path: "nowhere".into(),
        reference: "HEAD".into(),
    };
    let id = fixture.start(source, none());
    assert_eq!(fixture.settled(&id).status, TaskStatus::Failed);
    (fixture, id)
}

#[test]
fn a_public_repository_is_named_and_the_report_is_filed_on_gewu() {
    let (fixture, id) = failed();
    let github = GitHub::recorded(Recorder::signed_in("ada"));
    let report = fixture
        .workbench
        .failure_report(&id, &github)
        .expect("report");
    assert!(report.public);
    assert_eq!(report.repository, "Roger-luo/gewu");
    assert!(
        report
            .body
            .contains("[acme/demo](https://github.com/acme/demo)")
    );
    assert!(
        report.body.contains("no directory `nowhere`"),
        "{}",
        report.body
    );
    let receipt = fixture
        .workbench
        .send_failure_report(&id, &report, &github)
        .expect("sent");
    assert!(receipt.failure.is_none(), "{receipt:?}");
    let [posted] = receipt.posted.as_slice() else {
        panic!("one issue: {receipt:?}");
    };
    assert!(
        posted
            .url
            .starts_with("https://github.com/Roger-luo/gewu/issues/")
    );
}

#[test]
fn a_private_or_unconfirmed_repository_is_not_named() {
    let (fixture, id) = failed();
    let recorder = Recorder::signed_in("ada");
    recorder.make_private("acme/demo");
    for github in [
        GitHub::recorded(recorder),
        GitHub::recorded(Recorder::default()),
    ] {
        let report = fixture
            .workbench
            .failure_report(&id, &github)
            .expect("report");
        assert!(!report.public);
        assert!(!report.body.contains("acme/demo"), "{}", report.body);
        assert!(report.body.contains("- **Repository:** not named"));
    }
}

#[test]
fn only_the_report_the_reviewer_read_is_sent() {
    let (fixture, id) = failed();
    let github = GitHub::recorded(Recorder::signed_in("ada"));
    let mut report = fixture
        .workbench
        .failure_report(&id, &github)
        .expect("report");
    report.body.push_str("\nsomething the reviewer never saw\n");
    let refused = fixture
        .workbench
        .send_failure_report(&id, &report, &github)
        .expect_err("a changed report is refused");
    assert!(refused.to_string().contains("read it again"), "{refused}");
}

#[test]
fn a_review_that_did_not_fail_has_nothing_to_report() {
    let fixture = Fixture::new();
    let id = fixture.start(range(), none());
    assert_ne!(fixture.settled(&id).status, TaskStatus::Failed);
    let github = GitHub::recorded(Recorder::signed_in("ada"));
    assert!(fixture.workbench.failure_report(&id, &github).is_err());
}
