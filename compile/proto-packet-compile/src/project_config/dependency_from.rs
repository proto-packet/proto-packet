use crate::{GitDependency, GitVersion};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The place a dependency is from.
#[must_use]
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[serde(try_from = "DependencyKeys", into = "DependencyKeys")]
pub enum DependencyFrom {
    /// The path of its root folder, from the folder of the config file.
    Path(PathBuf),

    /// A git repository.
    Git(GitDependency),
}

/// The keys of a place in a config file.
#[must_use]
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct DependencyKeys {
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    git: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rev: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    root: Option<PathBuf>,
}

impl TryFrom<DependencyKeys> for DependencyFrom {
    type Error = &'static str;

    fn try_from(keys: DependencyKeys) -> Result<Self, Self::Error> {
        match keys {
            DependencyKeys {
                path: Some(path),
                git: None,
                tag: None,
                rev: None,
                root: None,
            } => Ok(Self::Path(path)),
            DependencyKeys { path: Some(_), .. } => Err("`path` can't have another key"),
            DependencyKeys {
                git: Some(url),
                tag,
                rev,
                root,
                ..
            } => {
                let version: GitVersion = match (tag, rev) {
                    (Some(tag), None) => GitVersion::new_tag(tag)?,
                    (None, Some(rev)) => GitVersion::new_rev(rev)?,
                    _ => return Err("`git` needs either a `tag` or a `rev`"),
                };
                let git: GitDependency = GitDependency::new(url.as_str(), version)?;
                Ok(Self::Git(git.with_root(root.unwrap_or_default())?))
            }
            _ => Err("a dependency needs either a `path` or a `git`"),
        }
    }
}

impl From<DependencyFrom> for DependencyKeys {
    fn from(from: DependencyFrom) -> Self {
        let git: GitDependency = match from {
            DependencyFrom::Path(path) => {
                return Self {
                    path: Some(path),
                    ..Self::default()
                };
            }
            DependencyFrom::Git(git) => git,
        };
        let (tag, rev): (Option<String>, Option<String>) = match git.version() {
            GitVersion::Tag(tag) => (Some(tag.clone()), None),
            GitVersion::Rev(rev) => (None, Some(rev.clone())),
        };
        Self {
            path: None,
            git: Some(git.url().to_string()),
            tag,
            rev,
            root: Some(git.root().to_path_buf()),
        }
    }
}
