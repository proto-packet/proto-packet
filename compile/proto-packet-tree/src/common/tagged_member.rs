use crate::{Reserved, TreeError, TypeName};
use std::num::NonZeroU16;

/// A member of a type with a name & a tag number. (ex: a message field)
pub(crate) trait TaggedMember {
    /// Gets the name.
    fn member_name(&self) -> &str;

    /// Gets the tag number.
    fn member_tag_number(&self) -> NonZeroU16;

    /// Creates the error of a member of the type with the `type_name` with this member's name.
    fn duplicate_name_error(&self, type_name: TypeName) -> TreeError;
}

/// Checks if the `member` can be added to the `members` of the type with the `type_name`.
///
/// # Note
/// - The member can't have the name or the tag number of another member, or a `reserved` one.
pub(crate) fn can_add_member<M>(
    type_name: &TypeName,
    reserved: &Reserved,
    members: &[M],
    member: &M,
) -> Result<(), TreeError>
where
    M: TaggedMember,
{
    let (name, tag_number): (&str, NonZeroU16) = (member.member_name(), member.member_tag_number());
    if members.iter().any(|other: &M| other.member_name() == name) {
        return Err(member.duplicate_name_error(type_name.clone()));
    }
    if members
        .iter()
        .any(|other: &M| other.member_tag_number() == tag_number)
    {
        let type_name: TypeName = type_name.clone();
        return Err(TreeError::DuplicateTagNumber {
            type_name,
            tag_number,
        });
    }
    reserved.allows_member(type_name, tag_number, name)
}
