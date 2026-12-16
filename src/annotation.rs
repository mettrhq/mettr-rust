use std::time::SystemTime;

use serde::Serialize;

use crate::time::utc;

/// A change noted under the traffic chart, from a deploy script or CI.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Annotation {
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ts: Option<String>,
}

impl Annotation {
    /// What changed, up to 120 characters.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            url: None,
            ts: None,
        }
    }

    /// A link to it: the release, the pull request.
    #[must_use]
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// When it happened, if not now.
    #[must_use]
    pub fn at(mut self, at: impl Into<SystemTime>) -> Self {
        self.ts = Some(utc(at.into()));
        self
    }
}
