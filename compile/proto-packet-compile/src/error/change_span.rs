use crate::Finding;
use lex::lexer::Span;
use proto_packet_breaking::BreakingChange;
use proto_packet_parse::{MemberTree, SchemaFileTree, TypeDecTree};

impl Finding for BreakingChange {
    //! # Note
    //! - A removed type is found in the old schema file, and any other change in the new one.
    //! - A change of a member the new type has is at the member, and any other is at the type.

    fn code(&self) -> &'static str {
        BreakingChange::code(self)
    }

    fn span_in(&self, source: &str) -> Option<Span> {
        let tree: SchemaFileTree = SchemaFileTree::parse_source(source).ok()?;
        let type_name: &str = self.name().to_ref().type_name().value();
        let type_dec: &TypeDecTree = tree.type_dec_with_name(source, type_name)?;
        let member_name: Option<&str> =
            match self {
                Self::FieldTypeChanged { field_name, .. }
                | Self::FieldTagChanged { field_name, .. } => Some(field_name.value()),
                Self::CaseTagChanged { case_name, .. }
                | Self::CaseTypeChanged { case_name, .. } => Some(case_name.value()),
                Self::CallTypeChanged { call_name, .. }
                | Self::SubServiceChanged { call_name, .. } => Some(call_name.value()),
                Self::FieldRenamed { new, .. } => Some(new.value()),
                Self::CaseRenamed { new, .. } => Some(new.value()),
                _ => None,
            };
        let member: Option<&dyn MemberTree> = member_name
            .and_then(|member_name: &str| type_dec.member_with_name(source, member_name));
        Some(member.map_or_else(|| type_dec.type_name(), MemberTree::member_name))
    }
}
