use crate::{StructFieldTree, TypeBodyTree};

/// A parsed struct.
pub type StructTree = TypeBodyTree<StructFieldTree>;
