use gewu_github::Slug;

use super::draft::Failure;

/// Text replaced before anything leaves the machine, most specific first.
pub(super) struct Redaction(Vec<(String, &'static str)>);

impl Redaction {
    /// Always the task's checkout and the home directory. For a repository
    /// not known to be public, also its path, remote, name, and the review's
    /// title, which for a pull request is the pull request's own.
    pub(super) fn of(failure: &Failure) -> Self {
        let mut pairs = Vec::new();
        if let Some(root) = &failure.record.root {
            pairs.push((root.display().to_string(), "<checkout>"));
        }
        if failure.public.is_none() {
            pairs.push((
                failure.repository_path.display().to_string(),
                "<repository>",
            ));
            if let Some(url) = &failure.remote_url {
                pairs.push((url.clone(), "<remote>"));
            }
            if let Some(slug) = failure
                .remote_url
                .as_deref()
                .and_then(Slug::from_remote_url)
            {
                pairs.push((slug.to_string(), "<repository>"));
            }
            pairs.push((failure.record.title.clone(), "<title>"));
        }
        if let Some(home) = &failure.home {
            pairs.push((home.display().to_string(), "~"));
        }
        pairs.retain(|(needle, _)| needle.trim().len() > 1);
        Self(pairs)
    }

    pub(super) fn apply(&self, text: &str) -> String {
        self.0.iter().fold(text.to_owned(), |text, (needle, with)| {
            text.replace(needle, with)
        })
    }
}
