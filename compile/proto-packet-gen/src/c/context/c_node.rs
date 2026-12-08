/// A C struct of the generated header, which is defined after the C structs it holds.
#[must_use]
#[derive(Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
pub(crate) enum CNode {
    /// The struct, the message or the variant with the index in the context.
    TypeDec(usize),

    /// The list, the set, the map or the option with the atom.
    Shape(String),

    /// The entry of the map with the atom.
    Entry(String),
}
