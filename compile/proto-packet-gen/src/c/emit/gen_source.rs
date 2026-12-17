use crate::c::{CContext, CGenerator, CType, CTypeDec};
use crate::{GeneratedFile, SchemaWriter};
use proto_packet_tree::TypeDec;

impl CGenerator {
    //! Source

    /// Generates the source file of the `context`: the codec & the `pp_type` of each type, the
    /// `pp_type` of each shape, & the `pp_service_info` of each service.
    ///
    /// # Note
    /// - The header declares each `pp_type`, so a type can hold itself through a shape.
    /// - The functions of the codecs are declared first, so a codec can call any other.
    pub(crate) fn gen_source(&self, context: &CContext<'_>) -> GeneratedFile {
        let mut code: String = format!(
            "#include \"{}\"\n\n#include <stddef.h>\n",
            self.header_file_name()
        );
        self.write_dependency_checks(context, &mut code);
        self.write_codec_decs(context, &mut code);
        for type_dec in context.type_decs() {
            self.write_codec(context, type_dec, &mut code);
            match type_dec.type_dec {
                TypeDec::Struct(_) => self.write_struct_type(context, type_dec, &mut code),
                TypeDec::Message(_) => self.write_message_type(context, type_dec, &mut code),
                TypeDec::Enum(_) => self.write_enum_type(context, type_dec, &mut code),
                TypeDec::Variant(_) => self.write_variant_type(context, type_dec, &mut code),
                TypeDec::Service(_) => {}
            }
        }
        for (c_type, _) in context.shapes().values() {
            self.write_shape_type(context, c_type, &mut code);
        }
        for service in context.services() {
            self.write_service_info(context, service, &mut code);
        }
        self.write_type_list(context, &mut code);
        self.generated_file(self.source_path(), code)
    }

    /// Gets the `PP_KIND_*` constant name for a value `type_dec`.
    pub(crate) const fn c_kind(type_dec: &TypeDec) -> &'static str {
        match type_dec {
            TypeDec::Struct(_) => "PP_KIND_STRUCT",
            TypeDec::Message(_) => "PP_KIND_MESSAGE",
            TypeDec::Enum(_) => "PP_KIND_ENUM",
            TypeDec::Variant(_) => "PP_KIND_VARIANT",
            TypeDec::Service(_) => "",
        }
    }

    /// Writes compile-time `_Static_assert` checks for every used direct dependency type.
    fn write_dependency_checks(&self, context: &CContext<'_>, code: &mut String) {
        if context.used_dependencies().is_empty() {
            return;
        }
        code.push_str("\n// The dependencies must be of the same schemas as this code.\n");
        for (name, type_dec) in context.used_dependencies() {
            let c_name: &str = context.type_name(name.value());
            let kind: &str = Self::c_kind(type_dec);
            let fixed_size: Option<usize> = match type_dec {
                TypeDec::Struct(_) | TypeDec::Enum(_) => context.layout().fixed_size(name.to_ref()),
                _ => None,
            };
            let message: String = self.string_literal(
                format!("`{}` is from another version of its schema", name.value()).as_str(),
            );
            self.write_list(
                code,
                0,
                "_Static_assert(",
                &[format!("{c_name}_kind == {kind}"), message.clone()],
                ");",
                false,
            );
            self.write_list(
                code,
                0,
                "_Static_assert(",
                &[
                    format!(
                        "{c_name}_fixed_size == {}",
                        self.fixed_size_text(fixed_size)
                    ),
                    message,
                ],
                ");",
                false,
            );
        }
    }

    /// Writes the list of every type of the `context`.
    ///
    /// # Note
    /// - A C array can't be empty, so the list of no types has a `NULL`.
    fn write_type_list(&self, context: &CContext<'_>, code: &mut String) {
        let prefix: &str = context.prefix();
        code.push_str(&format!(
            "\nconst pp_type *const {prefix}packet_types[] = {{\n"
        ));
        for type_dec in context.type_decs() {
            let name: &str = context.type_dec_name(type_dec);
            code.push_str(&format!("{}&{name}_type,\n", Self::INDENT));
        }
        if context.type_decs().is_empty() {
            code.push_str(&format!("{}NULL,\n", Self::INDENT));
        }
        code.push_str("};\n\n");
        let count: usize = context.type_decs().len();
        code.push_str(&format!(
            "const size_t {prefix}packet_type_count = {count};\n"
        ));
    }

    /// Writes the `pp_type` of the `type_dec` of the `kind`.
    pub(crate) fn write_named_type(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
        kind: &str,
        code: &mut String,
    ) {
        let name: &str = context.type_dec_name(type_dec);
        let fixed_size: Option<usize> = match type_dec.type_dec {
            TypeDec::Struct(_) | TypeDec::Enum(_) => context
                .layout()
                .fixed_size(type_dec.qualified_name().to_ref()),
            _ => None,
        };
        let codec: String = if Self::has_codec(type_dec) {
            format!("&{name}_codec")
        } else {
            "NULL".to_string()
        };
        let items: Vec<String> = vec![
            kind.to_string(),
            format!("sizeof({name})"),
            format!("_Alignof({name})"),
            self.fixed_size_text(fixed_size),
            self.string_literal(type_dec.schema_name().as_str()),
            format!("&{name}_info"),
            codec,
        ];
        code.push('\n');
        self.write_list(
            code,
            0,
            format!("const pp_type {name}_type = {{").as_str(),
            &items,
            "};",
            true,
        );
    }

    /// Gets the text of the `fixed_size` of a `pp_type`.
    pub(crate) fn fixed_size_text(&self, fixed_size: Option<usize>) -> String {
        match fixed_size {
            Some(size) => size.to_string(),
            None => "PP_VARIABLE_SIZE".to_string(),
        }
    }

    /// Writes the `pp_type` of the shape of the `c_type`, with its info.
    fn write_shape_type(&self, context: &CContext<'_>, c_type: &CType, code: &mut String) {
        let Some((kind, info_type, info)) = Self::shape_info(context, c_type) else {
            return;
        };
        let descriptor: String = context.descriptor(c_type);
        let name: &str = descriptor.strip_suffix("_type").unwrap_or(&descriptor);
        code.push('\n');
        let head: String = format!("static const {info_type} {name}_info = {{");
        self.write_list(code, 0, head.as_str(), &info, "};", true);
        let size: String = context.declare(c_type, "");
        let items: Vec<String> = vec![
            kind.to_string(),
            format!("sizeof({size})"),
            format!("_Alignof({size})"),
            self.fixed_size_text(context.fixed_size(c_type)),
            self.string_literal(SchemaWriter.type_tag_text(&c_type.type_tag()).as_str()),
            format!("&{name}_info"),
            "NULL".to_string(),
        ];
        code.push('\n');
        let head: String = format!("const pp_type {descriptor} = {{");
        self.write_list(code, 0, head.as_str(), &items, "};", true);
    }

    /// Gets the kind, the info type & the info items of the shape of the `c_type`, if it is one.
    fn shape_info(
        context: &CContext<'_>,
        c_type: &CType,
    ) -> Option<(&'static str, &'static str, Vec<String>)> {
        let descriptor: String = context.descriptor(c_type);
        let name: &str = descriptor.strip_suffix("_type").unwrap_or(&descriptor);
        let base = |base: &CType| -> String { format!("&{}", context.descriptor(base)) };
        let view: String = format!("offsetof({}, value)", context.view_type(c_type));
        Some(match c_type {
            CType::List(element) => ("PP_KIND_LIST", "pp_list_info", vec![base(element)]),
            CType::Set(element) => ("PP_KIND_SET", "pp_list_info", vec![base(element)]),
            CType::Map(key, value) => (
                "PP_KIND_MAP",
                "pp_map_info",
                Self::map_info(name, base(key), base(value)),
            ),
            CType::Array(len, element) => (
                "PP_KIND_ARRAY",
                "pp_array_info",
                vec![base(element), len.to_string()],
            ),
            CType::Option(value) => {
                let offset: String = format!("offsetof({name}, value)");
                (
                    "PP_KIND_OPTION",
                    "pp_option_info",
                    vec![base(value), offset, view],
                )
            }
            CType::OptionBox(value) => (
                "PP_KIND_OPTION_BOX",
                "pp_option_info",
                vec![base(value), "0".to_string(), view],
            ),
            CType::Boxed(value) => (
                "PP_KIND_BOX",
                "pp_option_info",
                vec![base(value), "0".to_string(), "0".to_string()],
            ),
            CType::Fixed(fixed) => (
                if fixed.is_i64() {
                    "PP_KIND_FIXED64"
                } else {
                    "PP_KIND_FIXED128"
                },
                "pp_fixed_info",
                vec![fixed.precision().to_string(), fixed.scale().to_string()],
            ),
            CType::Scalar(_) | CType::Named(_) => return None,
        })
    }

    /// Gets the info items of the map shape with the C `name`, & with the `key` & `value` types.
    fn map_info(name: &str, key: String, value: String) -> Vec<String> {
        vec![
            key,
            value,
            format!("sizeof({name}_Entry)"),
            format!("_Alignof({name}_Entry)"),
            format!("offsetof({name}_Entry, value)"),
        ]
    }
}
