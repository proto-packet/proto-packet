use crate::Docs;
use crate::go::{GoCode, GoFile};
use proto_packet_tree::{WithComments, WithDeprecated};

/// The paragraph of a doc comment that marks an element deprecated.
pub(crate) const DEPRECATED: &str = "Deprecated: the schema deprecates it.";

/// Gets the lines of the doc comment of the `member`.
pub(crate) fn doc_lines<M>(member: &M) -> Vec<String>
where
    M: WithComments + WithDeprecated,
{
    Docs::of_member(member).prose(DEPRECATED)
}

/// A member of a Go struct or a const block, which `gofmt` aligns with its neighbors.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct GoMember {
    /// The lines of the doc comment.
    pub(crate) comments: Vec<String>,

    /// The name.
    pub(crate) name: String,

    /// The rest of the line after the name. (ex: the type)
    pub(crate) rest: String,
}

impl GoFile<'_> {
    //! Members

    /// Writes the `members` like `gofmt` writes them.
    ///
    /// # Note
    /// - A commented member after the first has a blank line before it.
    /// - A run of members from a commented member, or from the first, has its names aligned.
    pub(crate) fn write_members(&self, code: &mut GoCode, members: &[GoMember]) {
        let mut start: usize = 0;
        while start < members.len() {
            let mut end: usize = start + 1;
            while end < members.len() && members[end].comments.is_empty() {
                end += 1;
            }
            let width: usize = members[start..end]
                .iter()
                .map(|member: &GoMember| member.name.len())
                .max()
                .unwrap_or_default();
            for member in &members[start..end] {
                if !member.comments.is_empty() {
                    if start > 0 {
                        code.blank();
                    }
                    code.comments(member.comments.as_slice());
                }
                code.line(format!("{:width$} {}", member.name, member.rest).as_str());
            }
            start = end;
        }
    }
}
