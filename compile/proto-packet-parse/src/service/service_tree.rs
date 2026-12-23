use crate::{ServiceMemberTree, TypeBodyTree};

/// A parsed service.
pub type ServiceTree = TypeBodyTree<ServiceMemberTree>;
