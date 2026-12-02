use crate::IndexedFile;
use lex::lexer::Span;
use proto_packet_parse::{ReservedItemTree, ReservedTree, TypeDecTree};
use proto_packet_tree::{CallName, CaseName, FieldName};

/// A renamer of the fields, cases & calls of the types of a schema file.
///
/// # Note
/// - A field, a case or a call is only named where it is declared, so a rename is one edit.
#[derive(Copy, Clone, Debug)]
pub(crate) struct MemberRenamer<'a> {
    file: &'a IndexedFile,
}

/// The kind of the members of a type.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum MemberKind {
    /// A field of a struct or a message.
    Field,

    /// A case of an enum or a variant.
    Case,

    /// A call of a service.
    Call,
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
        let (kind, names): (MemberKind, Vec<Span>) = members(type_dec);
        let checked: Result<(), String> = match kind {
            MemberKind::Field => FieldName::new(new_name).map(|_| ()),
            MemberKind::Case => CaseName::new(new_name).map(|_| ()),
            MemberKind::Call => CallName::new(new_name).map(|_| ()),
        }
        .map_err(|error| error.to_string());
        checked?;
        let source: &str = self.file.source();
        if reserved(type_dec)
            .iter()
            .flat_map(|tree: &ReservedTree| tree.items.iter())
            .any(|item: &ReservedItemTree| {
                matches!(item, ReservedItemTree::Name(span) if span.text(source) == new_name)
            })
        {
            return Err(format!(
                "`{new_name}` is reserved in `{}`",
                type_dec.type_name().text(source)
            ));
        }
        if names
            .iter()
            .any(|other: &Span| *other != name && other.text(source) == new_name)
        {
            let kind: &str = match kind {
                MemberKind::Field => "field",
                MemberKind::Case => "case",
                MemberKind::Call => "call",
            };
            return Err(format!(
                "`{new_name}` already names a {kind} of `{}`",
                type_dec.type_name().text(source)
            ));
        }
        Ok(Some(name))
    }

    /// Gets the name of the member at the byte `offset`, with its type declaration.
    fn member_at(&self, offset: usize) -> Option<(Span, &TypeDecTree)> {
        let contains =
            |span: &Span| span.offset() as usize <= offset && offset <= span.end() as usize;
        self.file
            .tree()
            .type_decs
            .iter()
            .find_map(|type_dec: &TypeDecTree| {
                let (_, names): (MemberKind, Vec<Span>) = members(type_dec);
                names
                    .into_iter()
                    .find(contains)
                    .map(|name: Span| (name, type_dec))
            })
    }
}

/// Gets the reserved statements of the `type_dec`.
fn reserved(type_dec: &TypeDecTree) -> &[ReservedTree] {
    match type_dec {
        TypeDecTree::Struct(structure) => structure.reserved.as_slice(),
        TypeDecTree::Message(message) => message.reserved.as_slice(),
        TypeDecTree::Enum(enumeration) => enumeration.reserved.as_slice(),
        TypeDecTree::Variant(variant) => variant.reserved.as_slice(),
        TypeDecTree::Service(service) => service.reserved.as_slice(),
    }
}

/// Gets the kind of the members of the `type_dec`, & the name of each.
fn members(type_dec: &TypeDecTree) -> (MemberKind, Vec<Span>) {
    match type_dec {
        TypeDecTree::Struct(structure) => (
            MemberKind::Field,
            structure
                .members
                .iter()
                .map(|field| field.field_name)
                .collect(),
        ),
        TypeDecTree::Message(message) => (
            MemberKind::Field,
            message
                .members
                .iter()
                .map(|field| field.field_name)
                .collect(),
        ),
        TypeDecTree::Enum(enumeration) => (
            MemberKind::Case,
            enumeration
                .members
                .iter()
                .map(|case| case.case_name)
                .collect(),
        ),
        TypeDecTree::Variant(variant) => (
            MemberKind::Case,
            variant.members.iter().map(|case| case.case_name).collect(),
        ),
        TypeDecTree::Service(service) => (
            MemberKind::Call,
            service.members.iter().map(|call| call.call_name).collect(),
        ),
    }
}
