/// The most levels a value nests, counting itself.
///
/// # Note
/// - A struct, a message and a variant is each a level, and a value in it is a level below it.
/// - A list, an array and a map isn't a level, so its elements are at the level of what holds it.
pub const MAX_NESTED_LEVELS: usize = 64;
