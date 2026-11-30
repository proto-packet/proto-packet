use crate::{MessageFieldTree, TypeBodyTree};

/// A parsed message.
pub type MessageTree = TypeBodyTree<MessageFieldTree>;
