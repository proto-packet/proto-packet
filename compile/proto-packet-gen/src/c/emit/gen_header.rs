use crate::c::{CContext, CGenerator, CNode, CTypeDec};
use crate::{GeneratedFile, SchemaWriter};
use proto_packet_tree::TypeDec;

impl CGenerator {
    //! Header

    /// Generates the header of the `context`.
    ///
    /// # Note
    /// - The enums go first, since they are `uint16_t` values that need no other type.
    /// - Every C struct is declared before any is defined, so a pointer can be to any of them.
    /// - The C structs are defined in an order where each comes after the ones it holds.
    /// - The C structs of the forms and the views come after them, since a view can be a C value.
    /// - The services go last, since they need the types of their calls.
    /// - Each service is after its sub-services, since its client gets their clients.
    pub(crate) fn gen_header(&self, context: &CContext<'_>) -> GeneratedFile {
        let guard: String = self.include_guard();
        let mut code: String = format!("#ifndef {guard}\n#define {guard}\n\n");
        if !context.dependency_headers().is_empty() {
            for header in context.dependency_headers() {
                code.push_str(&format!("#include \"{header}\"\n"));
            }
            code.push('\n');
        }
        code.push_str("#include <proto_packet.h>\n\n");
        code.push_str("#ifdef __cplusplus\nextern \"C\" {\n#endif\n");
        self.write_definitions(context, &mut code);
        self.write_form_types(context, &mut code);
        self.write_view_types(context, &mut code);
        code.push('\n');
        self.write_type_list_dec(context, &mut code);
        self.write_shape_type_decs(context, &mut code);
        self.write_view_functions(context, &mut code);
        for type_dec in context.type_decs() {
            self.write_functions(context, type_dec, &mut code);
        }
        for service in context.service_order() {
            self.write_service(context, service, &mut code);
        }
        code.push_str("\n#ifdef __cplusplus\n}\n#endif\n\n#endif\n");
        self.generated_file(self.header_path(), code)
    }

    /// Writes the enums, and then the declaration and the definition of each C struct.
    fn write_definitions(&self, context: &CContext<'_>, code: &mut String) {
        for type_dec in context.type_decs() {
            if let TypeDec::Enum(_) = type_dec.type_dec {
                code.push('\n');
                self.write_enum(context, type_dec, code);
            }
        }
        let order: Vec<CNode> = context.definition_order();
        if !order.is_empty() {
            code.push('\n');
        }
        for node in &order {
            let name: String = self.node_name(context, node);
            let declaration: String = format!("typedef struct {name} {name}");
            self.write_declaration(code, 0, declaration.as_str(), ";");
        }
        for node in &order {
            code.push('\n');
            self.write_node(context, node, code);
        }
    }

    /// Gets the name of the include guard of the header.
    fn include_guard(&self) -> String {
        match self.package() {
            Some(package) => format!("{}_PACKET_H", package.to_ascii_uppercase()),
            None => "PACKET_H".to_string(),
        }
    }

    /// Gets the C name of the `node`.
    pub(crate) fn node_name(&self, context: &CContext<'_>, node: &CNode) -> String {
        match node {
            CNode::TypeDec(index) => context
                .type_dec_name(&context.type_decs()[*index])
                .to_string(),
            CNode::Shape(atom) => format!("{}{atom}", context.prefix()),
            CNode::Entry(atom) => format!("{}{atom}_Entry", context.prefix()),
        }
    }

    /// Writes the definition of the C struct of the `node`.
    fn write_node(&self, context: &CContext<'_>, node: &CNode, code: &mut String) {
        match node {
            CNode::TypeDec(index) => {
                let type_dec: &CTypeDec<'_> = &context.type_decs()[*index];
                match type_dec.type_dec {
                    TypeDec::Struct(_) => self.write_struct(context, type_dec, code),
                    TypeDec::Message(_) => self.write_message(context, type_dec, code),
                    TypeDec::Variant(_) => self.write_variant(context, type_dec, code),
                    TypeDec::Enum(_) | TypeDec::Service(_) => {}
                }
            }
            CNode::Shape(atom) => self.write_shape(context, atom, code),
            CNode::Entry(atom) => self.write_entry(context, atom, code),
        }
    }

    /// Writes the declaration of the list of every type of the `context`.
    fn write_type_list_dec(&self, context: &CContext<'_>, code: &mut String) {
        let prefix: &str = context.prefix();
        self.write_doc(
            code,
            0,
            &["Every type, in the order of the schema files.".to_string()],
        );
        code.push_str(&format!(
            "extern const pp_type *const {prefix}packet_types[];\n\n"
        ));
        self.write_doc(
            code,
            0,
            &[format!("The number of types in `{prefix}packet_types`.")],
        );
        code.push_str(&format!("extern const size_t {prefix}packet_type_count;\n"));
    }

    /// Writes the declaration of the `pp_type` of each shape, for the functions of the runtime.
    fn write_shape_type_decs(&self, context: &CContext<'_>, code: &mut String) {
        for (c_type, _) in context.shapes().values() {
            let text: String = SchemaWriter.type_tag_text(&c_type.type_tag());
            code.push('\n');
            self.write_doc(code, 0, &[format!("The type of `{text}`.")]);
            let declaration: String =
                format!("extern const pp_type {}", context.descriptor(c_type));
            self.write_declaration(code, 0, declaration.as_str(), ";");
        }
    }
}
