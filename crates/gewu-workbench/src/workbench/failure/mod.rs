//! Reporting a failed review to Gewu's maintainers: an issue on Gewu's own
//! repository that the reviewer reads in full before anything is sent.

mod draft;
mod redaction;

use gewu_github::{GitHub, Receipt, Recorder};
use gewu_review::{IssueBundle, IssueDraft, Plan};
use serde::{Deserialize, Serialize};

use super::Workbench;
use crate::{TaskStatus, WorkbenchError};
use draft::Failure;

/// The issue a failed review would file, exactly as it would be sent.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FailureReport {
    /// Where it is filed: Gewu's repository.
    pub repository: String,
    pub title: String,
    /// Markdown.
    pub body: String,
    /// GitHub says the reviewed repository is public, so the report names it
    /// and carries what the agent read and wrote.
    pub public: bool,
}

impl FailureReport {
    fn plan(&self) -> Plan {
        Plan {
            pull_request: None,
            code_issues: None,
            gewu_issues: Some(IssueBundle {
                repository: self.repository.clone(),
                tracking: None,
                issues: vec![IssueDraft {
                    feedback_id: None,
                    title: self.title.clone(),
                    body: self.body.clone(),
                }],
            }),
        }
    }
}

impl Workbench {
    /// The report `task_id`'s failure would file. Building it sends nothing;
    /// it only asks GitHub whether the reviewed repository is public, and
    /// signed out the answer is no.
    pub fn failure_report(
        &self,
        task_id: &str,
        github: &GitHub,
    ) -> Result<FailureReport, WorkbenchError> {
        let remote = self.remote(task_id)?;
        let public = remote.slug.filter(|slug| {
            github
                .with_transport(|transport| slug.is_public(transport))
                .unwrap_or(false)
        });
        let failure = {
            let mut state = self.state()?;
            let task = state.task(task_id)?;
            if task.record.status != TaskStatus::Failed {
                return Err(WorkbenchError::invalid(
                    "only a failed review can be reported",
                ));
            }
            let record = task.record.clone();
            let events = task.log.since(0).events;
            let repository_path = state.repository(&record.repository_id)?.path.clone();
            Failure {
                harness: record.root.as_ref().and_then(|root| {
                    std::fs::read_to_string(root.join(".gewu/harness/state.json")).ok()
                }),
                record,
                events,
                repository_path,
                remote_url: remote.url,
                public,
                home: std::env::var_os("HOME").map(Into::into),
            }
        };
        Ok(failure.report())
    }

    /// Files `read`, the report the reviewer was shown, once it still
    /// matches what the failure would file now. Rehearsed when GitHub is
    /// set to rehearse.
    pub fn send_failure_report(
        &self,
        task_id: &str,
        read: &FailureReport,
        github: &GitHub,
    ) -> Result<Receipt, WorkbenchError> {
        if self.failure_report(task_id, github)? != *read {
            return Err(WorkbenchError::invalid(
                "the report changed since you read it; read it again before sending",
            ));
        }
        let plan = read.plan();
        if github.rehearsing() {
            let login = github
                .account()?
                .map_or_else(|| "you".to_owned(), |account| account.login);
            let mut receipt = gewu_github::publish(&Recorder::signed_in(&login), &plan);
            receipt.rehearsed = true;
            return Ok(receipt);
        }
        Ok(github.with_transport(|transport| gewu_github::publish(transport, &plan))?)
    }
}

#[cfg(test)]
mod tests;
