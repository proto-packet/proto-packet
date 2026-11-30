use crate::{EnumCaseTree, TypeBodyTree};

/// A parsed enum.
pub type EnumTree = TypeBodyTree<EnumCaseTree>;
