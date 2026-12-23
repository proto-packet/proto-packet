use crate::c::{CContext, CType, CTypeDec};
use proto_packet_tree::{QualifiedName, TypeTag};
use std::collections::BTreeMap;

impl CContext<'_> {
    //! Views

    /// Checks if the `name` is of an enum, whose view is its C value.
    pub(crate) fn is_enum(&self, name: &QualifiedName) -> bool {
        self.layout().is_enum(&TypeTag::Named(name.clone()))
    }

    /// Gets the C type of a value of the `c_type` without its boxes, as a ref reads it.
    pub(crate) fn unboxed(c_type: &CType) -> CType {
        CType::new(&c_type.type_tag())
    }

    /// Checks if the view of a value of the `c_type` is its C value. (ex: a number or a string)
    ///
    /// # Note
    /// - The view of an option is its C value when the view of its value is.
    pub(crate) fn is_native_view(&self, c_type: &CType) -> bool {
        match Self::unboxed(c_type) {
            CType::Scalar(_) | CType::Fixed(_) => true,
            CType::Named(name) => self.is_enum(&name),
            CType::Option(base) => self.is_native_view(&base),
            _ => false,
        }
    }

    /// Gets the name of the C type of the view of a value of the `c_type`, which a ref gets.
    ///
    /// # Note
    /// - A struct, a message or a variant is its ref, and an array, a list, a set or a map is too.
    /// - An option is its C struct, or a C struct of the view of its value. (ex: `x_Option_yRef`)
    pub(crate) fn view_type(&self, c_type: &CType) -> String {
        let unboxed: CType = Self::unboxed(c_type);
        match &unboxed {
            CType::Named(name) if !self.is_enum(name) => {
                format!("{}Ref", self.type_name(name.value()))
            }
            _ if self.is_native_view(&unboxed) => self.c_type_name(&unboxed),
            _ => format!("{}{}Ref", self.prefix(), self.atom(&unboxed)),
        }
    }

    /// Gets the C structs of the views of the shapes, by their names, with the first type
    /// declaration or service that holds each.
    ///
    /// # Note
    /// - They are the refs of the arrays, the lists, the sets and the maps.
    /// - They are the options whose views aren't their C values.
    pub(crate) fn view_shapes(&self) -> BTreeMap<String, (CType, CTypeDec<'_>)> {
        let mut views: BTreeMap<String, (CType, CTypeDec<'_>)> = BTreeMap::default();
        for (c_type, owner) in self.shapes().values() {
            let unboxed: CType = Self::unboxed(c_type);
            if !matches!(unboxed, CType::Named(_)) && !self.is_native_view(&unboxed) {
                views
                    .entry(self.view_type(&unboxed))
                    .or_insert((unboxed, *owner));
            }
        }
        views
    }
}
