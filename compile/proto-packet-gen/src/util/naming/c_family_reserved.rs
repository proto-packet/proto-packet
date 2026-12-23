use crate::is_listed;

/// The names that neither C nor C++ code can have, one on each line.
///
/// # Note
/// - They are the keywords and the alternative tokens of C++, since C code also builds as C++.
/// - They are the keywords of C23 that GNU C++ has too. (ex: `typeof`)
/// - They are the lowercase macros of the C standard library and of the system. (ex: `errno`)
/// - The C and the C++ generators each add the names only their own code can't have.
const C_FAMILY_RESERVED: &str = include_str!("c_family_reserved.txt");

/// Checks if the `name` is reserved in both C and C++. (ex: `class` or `errno`)
pub(crate) fn is_c_family_reserved(name: &str) -> bool {
    is_listed(C_FAMILY_RESERVED, name)
}
