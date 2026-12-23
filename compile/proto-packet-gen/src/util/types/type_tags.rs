use proto_packet_tree::{IntegerType, QualifiedName, TypeTag};

/// Checks if the `type_tag` is `u8`, whose lists and arrays are bytes.
#[must_use]
pub(crate) const fn is_byte(type_tag: &TypeTag) -> bool {
    matches!(type_tag, TypeTag::Integer(IntegerType::UnsignedInt8))
}

/// Gets the name of each named type in the `type_tag`.
///
/// # Note
/// - A name is there each time the `type_tag` has it. (ex: twice for `map<Id, Id>`)
pub(crate) fn named_types(type_tag: &TypeTag) -> Vec<&QualifiedName> {
    let mut names: Vec<&QualifiedName> = Vec::default();
    add_named_types(type_tag, &mut names);
    names
}

/// Adds the name of each named type in the `type_tag` to the `names`.
fn add_named_types<'a>(type_tag: &'a TypeTag, names: &mut Vec<&'a QualifiedName>) {
    match type_tag {
        TypeTag::General(_)
        | TypeTag::Integer(_)
        | TypeTag::Float(_)
        | TypeTag::Fixed(_)
        | TypeTag::Probability(_)
        | TypeTag::Time(_) => {}
        TypeTag::Named(name) => names.push(name),
        TypeTag::List { base }
        | TypeTag::Array { base, .. }
        | TypeTag::Set { base }
        | TypeTag::Option { base } => add_named_types(base, names),
        TypeTag::Map { key, value } => {
            add_named_types(key, names);
            add_named_types(value, names);
        }
    }
}

/// Gets the name of the named type a value of the `type_tag` holds by value, if it holds one.
///
/// # Note
/// - An array or an option holds its base type by value.
/// - A list, a set or a map holds its elements apart from itself, so it holds none by value.
pub(crate) fn named_type_by_value(type_tag: &TypeTag) -> Option<&QualifiedName> {
    match type_tag {
        TypeTag::Named(name) => Some(name),
        TypeTag::Array { base, .. } | TypeTag::Option { base } => named_type_by_value(base),
        TypeTag::General(_)
        | TypeTag::Integer(_)
        | TypeTag::Float(_)
        | TypeTag::Fixed(_)
        | TypeTag::Probability(_)
        | TypeTag::Time(_)
        | TypeTag::List { .. }
        | TypeTag::Set { .. }
        | TypeTag::Map { .. } => None,
    }
}
