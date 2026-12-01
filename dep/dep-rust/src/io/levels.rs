/// The most levels a value nests, counting itself.
///
/// # Note
/// - A struct, a message & a variant is each a level, & a value in it is a level below it.
/// - A list, an array & a map isn't a level, so its elements are at the level of what holds it.
pub const MAX_NESTED_LEVELS: usize = 64;
