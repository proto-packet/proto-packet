use crate::{ServiceCallTree, TypeBodyTree};

/// A parsed service.
pub type ServiceTree = TypeBodyTree<ServiceCallTree>;
