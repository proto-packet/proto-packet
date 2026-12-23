use crate::{IndexedFile, span_holds};
use lex::lexer::Span;
use proto_packet_parse::{MemberTree, ReservedItemTree, ReservedTree, TypeDecTree};
use proto_packet_tree::{CallName, CaseName, FieldName};

/// A renamer of the fields, cases and calls of the types of a schema file.
///
/// # Note
/// - A field, a case, a call or a sub-service is only named where it is declared, so a rename is one
///   edit.
#[derive(Copy, Clone, Debug)]
pub(crate) struct MemberRenamer<'a> {
    file: &'a IndexedFile,
}

impl<'a> MemberRenamer<'a> {
    //! Construction

    /// Creates a new [MemberRenamer] of the members of the types of the `file`.
    pub(crate) const fn new(file: &'a IndexedFile) -> Self {
        Self { file }
    }
}

impl MemberRenamer<'_> {
    //! Rename

    /// Gets the span of the name of the field, case or call at the byte `offset`.
    pub(crate) fn name_at(&self, offset: usize) -> Option<Span> {
        self.member_at(offset).map(|(name, _)| name)
    }

    /// Checks the rename of the member at the byte `offset` to the `new_name`.
    ///
    /// Returns the span of the name it replaces, or `None` if there is no member at the offset.
    ///
    /// # Errors
    /// Returns the message of why the member can't be renamed.
    /// - The `new_name` isn't a name of its kind.
    /// - The type of the member reserves the `new_name`.
    /// - Another member of its type already has the `new_name`.
    pub(crate) fn rename(&self, offset: usize, new_name: &str) -> Result<Option<Span>, String> {
        let Some((name, type_dec)) = self.member_at(offset) else {
            return Ok(None);
        };
        self.check_name(type_dec, new_name)?;
        let type_name: &str = type_dec.type_name().text(self.file.source());
        if self.is_reserved(type_dec, new_name) {
            return Err(format!("`{new_name}` is reserved in `{type_name}`"));
        }
        if self.is_named(type_dec, name, new_name) {
            let noun: &str = self.noun(type_dec);
            return Err(format!(
                "`{new_name}` already names a {noun} of `{type_name}`"
            ));
        }
        Ok(Some(name))
    }

    /// Gets the name of the member at the byte `offset`, with its type declaration.
    fn member_at(&self, offset: usize) -> Option<(Span, &TypeDecTree)> {
        self.file
            .tree()
            .type_decs
            .iter()
            .find_map(|type_dec: &TypeDecTree| {
                type_dec
                    .members()
                    .into_iter()
                    .map(|member: &dyn MemberTree| member.member_name())
                    .find(|name: &Span| span_holds(*name, offset))
                    .map(|name: Span| (name, type_dec))
            })
    }

    /// Checks that the `new_name` is a name of the members of the `type_dec`.
    ///
    /// # Errors
    /// Returns the message of why the `new_name` isn't such a name.
    fn check_name(&self, type_dec: &TypeDecTree, new_name: &str) -> Result<(), String> {
        match type_dec {
            TypeDecTree::Struct(_) | TypeDecTree::Message(_) => FieldName::new(new_name).map(drop),
            TypeDecTree::Enum(_) | TypeDecTree::Variant(_) => CaseName::new(new_name).map(drop),
            TypeDecTree::Service(_) => CallName::new(new_name).map(drop),
        }
        .map_err(|error| error.to_string())
    }

    /// Checks if the `type_dec` reserves the `new_name`.
    fn is_reserved(&self, type_dec: &TypeDecTree, new_name: &str) -> bool {
        let source: &str = self.file.source();
        type_dec
            .reserved()
            .iter()
            .flat_map(|tree: &ReservedTree| tree.items.iter())
            .any(|item: &ReservedItemTree| {
                matches!(item, ReservedItemTree::Name(span) if span.text(source) == new_name)
            })
    }

    /// Checks if a member of the `type_dec` other than the one with the `name` has the `new_name`.
    fn is_named(&self, type_dec: &TypeDecTree, name: Span, new_name: &str) -> bool {
        type_dec
            .members()
            .into_iter()
            .map(|member: &dyn MemberTree| member.member_name())
            .any(|other: Span| other != name && other.text(self.file.source()) == new_name)
    }

    /// Gets the words for a member of the `type_dec` in a message. (ex: `field`)
    const fn noun(&self, type_dec: &TypeDecTree) -> &'static str {
        match type_dec {
            TypeDecTree::Struct(_) | TypeDecTree::Message(_) => "field",
            TypeDecTree::Enum(_) | TypeDecTree::Variant(_) => "case",
            TypeDecTree::Service(_) => "call or a sub-service",
        }
    }
}
