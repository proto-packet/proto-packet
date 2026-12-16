/// The version of a git repository that a dependency is from.
///
/// # Note
/// - A branch isn't a version, since it has other commits over time.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub enum GitVersion {
    /// The name of a tag.
    Tag(String),

    /// The full hash of a commit.
    Rev(String),
}

impl GitVersion {
    //! Constants

    /// The characters that the name of a tag can't have, other than spaces and control characters.
    const INVALID_TAG_CHARS: [char; 7] = [':', '*', '?', '[', '\\', '^', '~'];

    /// The number of hex digits of the hash of a commit.
    const REV_LEN: usize = 40;
}

impl GitVersion {
    //! Construction

    /// Creates a new [GitVersion] from the name of a `tag`.
    ///
    /// # Errors
    /// Returns the rule that the `tag` breaks.
    pub fn new_tag(tag: String) -> Result<Self, &'static str> {
        let is_invalid =
            |c: char| c.is_whitespace() || c.is_control() || Self::INVALID_TAG_CHARS.contains(&c);
        if tag.is_empty() || tag.contains(is_invalid) || tag.contains("..") {
            return Err("`tag` must be the name of a git tag");
        }
        Ok(Self::Tag(tag))
    }

    /// Creates a new [GitVersion] from the full hash of a commit.
    ///
    /// # Errors
    /// Returns the rule that the `rev` breaks.
    pub fn new_rev(rev: String) -> Result<Self, &'static str> {
        if rev.len() != Self::REV_LEN || !rev.bytes().all(|byte: u8| byte.is_ascii_hexdigit()) {
            return Err("`rev` must be the full hash of a commit, which is 40 hex digits");
        }
        Ok(Self::Rev(rev.to_ascii_lowercase()))
    }
}

impl GitVersion {
    //! Properties

    /// Gets the name of the version in the remote repository. (ex: `refs/tags/v1.2.0`)
    #[must_use]
    pub fn remote_ref(&self) -> String {
        match self {
            Self::Tag(tag) => format!("refs/tags/{tag}"),
            Self::Rev(rev) => rev.clone(),
        }
    }
}
