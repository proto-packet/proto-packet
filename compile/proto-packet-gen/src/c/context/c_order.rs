use crate::c::CType;
use crate::c::{CContext, CNode, CTypeDec};
use crate::post_order;
use proto_packet_tree::{SubService, TypeDec};
use std::collections::BTreeMap;

impl CContext<'_> {
    //! Order

    /// Gets the C structs of the header in an order where each comes after the ones it holds.
    ///
    /// # Note
    /// - An enum is a `uint16_t`, so it isn't in the order.
    /// - A pointer to a C struct doesn't need it, but a pointer to an array needs its elements.
    /// - The entry of a map comes after the types of its key and its value.
    pub(crate) fn definition_order(&self) -> Vec<CNode> {
        let nodes: Vec<CNode> = self.nodes();
        let index_of: BTreeMap<&CNode, usize> = nodes
            .iter()
            .enumerate()
            .map(|(index, node): (usize, &CNode)| (node, index))
            .collect();
        let held: Vec<Vec<usize>> = nodes
            .iter()
            .map(|node: &CNode| {
                self.held_nodes(node)
                    .iter()
                    .filter_map(|held: &CNode| index_of.get(held).copied())
                    .collect()
            })
            .collect();
        post_order(&held)
            .into_iter()
            .map(|index: usize| nodes[index].clone())
            .collect()
    }

    /// Gets the services in an order where each comes after its sub-services.
    pub(crate) fn service_order(&self) -> Vec<&CTypeDec<'_>> {
        let services: &[CTypeDec<'_>] = self.services();
        let index_of: BTreeMap<String, usize> = services
            .iter()
            .enumerate()
            .map(|(index, service): (usize, &CTypeDec<'_>)| (service.schema_name(), index))
            .collect();
        let held: Vec<Vec<usize>> = services
            .iter()
            .map(|service: &CTypeDec<'_>| {
                self.sub_services(service.type_dec)
                    .into_iter()
                    .filter_map(|sub_service: &SubService| {
                        index_of.get(sub_service.service_name().value()).copied()
                    })
                    .collect()
            })
            .collect();
        post_order(&held)
            .into_iter()
            .map(|index: usize| &services[index])
            .collect()
    }

    /// Gets the C structs of the header, with the types in the order of the schema files.
    fn nodes(&self) -> Vec<CNode> {
        let mut nodes: Vec<CNode> = self
            .type_decs()
            .iter()
            .enumerate()
            .filter(|(_, type_dec): &(usize, &CTypeDec<'_>)| {
                !matches!(type_dec.type_dec, TypeDec::Enum(_))
            })
            .map(|(index, _): (usize, &CTypeDec<'_>)| CNode::TypeDec(index))
            .collect();
        for (atom, (c_type, _)) in self.shapes() {
            if c_type.is_shape_struct() {
                nodes.push(CNode::Shape(atom.clone()));
            }
        }
        for (atom, (c_type, _)) in self.shapes() {
            if matches!(c_type, CType::Map(_, _)) {
                nodes.push(CNode::Entry(atom.clone()));
            }
        }
        nodes
    }

    /// Gets the C structs the `node` holds by value.
    fn held_nodes(&self, node: &CNode) -> Vec<CNode> {
        let mut held: Vec<CNode> = Vec::default();
        match node {
            CNode::TypeDec(index) => {
                for member in self.members(self.type_decs()[*index].type_dec) {
                    if let Some(c_type) = &member.c_type {
                        self.add_held(c_type, &mut held);
                    }
                }
            }
            CNode::Shape(atom) => match self.shapes().get(atom) {
                Some((CType::List(base) | CType::Set(base), _)) => {
                    self.add_pointed(base, &mut held)
                }
                Some((CType::Option(base), _)) => self.add_held(base, &mut held),
                _ => {}
            },
            CNode::Entry(atom) => {
                if let Some((CType::Map(key, value), _)) = self.shapes().get(atom) {
                    self.add_held(key, &mut held);
                    self.add_held(value, &mut held);
                }
            }
        }
        held
    }

    /// Adds the C structs a value of the `c_type` holds to the `held` structs.
    fn add_held(&self, c_type: &CType, held: &mut Vec<CNode>) {
        match c_type {
            CType::Scalar(_) | CType::Fixed(_) => {}
            CType::Named(name) => {
                if let Some(index) = self.type_dec_index(name)
                    && !matches!(self.type_decs()[index].type_dec, TypeDec::Enum(_))
                {
                    held.push(CNode::TypeDec(index));
                }
            }
            CType::List(_) | CType::Set(_) | CType::Map(_, _) | CType::Option(_) => {
                held.push(CNode::Shape(self.atom(c_type)));
            }
            CType::Array(_, base) => self.add_held(base, held),
            CType::OptionBox(base) | CType::Boxed(base) => match base.as_ref() {
                CType::Array(_, element) => self.add_pointed(element, held),
                _ => self.add_pointed(base, held),
            },
        }
    }

    /// Adds the C structs a pointer to a value of the `c_type` needs to the `held` structs.
    ///
    /// # Note
    /// - A pointer to an array needs its elements, so a boxed array points to its first element.
    fn add_pointed(&self, c_type: &CType, held: &mut Vec<CNode>) {
        if let CType::Array(_, base) = c_type {
            self.add_held(base, held);
        }
    }
}
