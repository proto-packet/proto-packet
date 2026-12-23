use crate::c::{CContext, CGenerator, CTypeDec};
use proto_packet_tree::TypeDec;

/// A function of a type that calls the runtime with the `pp_type` of the type.
struct CFunction {
    /// The suffix of the name of the function, after the C name of the type and a `_`.
    suffix: &'static str,

    /// The parameters of the function.
    params: Vec<String>,

    /// The function of the runtime it calls.
    runtime: &'static str,

    /// The arguments of the call of the runtime, after the `pp_type`.
    args: &'static [&'static str],
}

impl CGenerator {
    //! Constants

    /// The suffixes of the global names of a type, after its C name and a `_`.
    ///
    /// # Note
    /// - The type, its info and its fields or cases are in the source file.
    pub(crate) const TYPE_SUFFIXES: [&'static str; 19] = [
        "type",
        "kind",
        "fixed_size",
        "info",
        "fields",
        "cases",
        "order",
        "codec",
        "measure",
        "write",
        "read",
        "encoded_len",
        "encode",
        "encode_arena",
        "decode",
        "compare",
        "write_json",
        "write_json_arena",
        "read_json",
    ];
}

impl CGenerator {
    //! Functions

    /// Writes the `pp_type` of the `type_dec`, and its functions that call the runtime.
    pub(crate) fn write_functions(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
        code: &mut String,
    ) {
        let name: &str = context.type_dec_name(type_dec);
        let kind: &str = Self::c_kind(type_dec.type_dec);
        let fixed_size: Option<usize> = match type_dec.type_dec {
            TypeDec::Struct(_) | TypeDec::Enum(_) => context
                .layout()
                .fixed_size(type_dec.qualified_name().to_ref()),
            _ => None,
        };
        code.push('\n');
        code.push_str(&format!("#define {name}_kind {kind}\n"));
        code.push_str(&format!(
            "#define {name}_fixed_size {}\n\n",
            self.fixed_size_text(fixed_size)
        ));
        self.write_declaration(
            code,
            0,
            format!("extern const pp_type {name}_type").as_str(),
            ";",
        );
        let mut functions: Vec<CFunction> = Self::binary_functions(name);
        functions.extend(Self::json_functions(name));
        for function in functions {
            self.write_function(name, &function, code);
        }
        self.write_form_functions(context, type_dec, code);
    }

    /// Writes the `function` of the type with the C `name`.
    fn write_function(&self, name: &str, function: &CFunction, code: &mut String) {
        code.push('\n');
        let head: String = format!("static inline pp_error {name}_{}(", function.suffix);
        self.write_list(code, 0, head.as_str(), &function.params, ") {", false);
        let mut args: Vec<String> = vec![format!("&{name}_type")];
        args.extend(function.args.iter().map(|arg: &&str| arg.to_string()));
        let head: String = format!("return {}(", function.runtime);
        self.write_list(code, 1, head.as_str(), &args, ");", false);
        code.push_str("}\n");
    }

    /// Gets the functions of the binary encoding of the type with the C `name`.
    fn binary_functions(name: &str) -> Vec<CFunction> {
        let value: String = format!("const {name} *value");
        vec![
            CFunction {
                suffix: "encoded_len",
                params: vec![value.clone(), "size_t *len".to_string()],
                runtime: "pp_encoded_len",
                args: &["value", "len"],
            },
            CFunction {
                suffix: "encode",
                params: Self::params(
                    &value,
                    &["uint8_t *buffer", "size_t capacity", "size_t *len"],
                ),
                runtime: "pp_encode",
                args: &["value", "buffer", "capacity", "len"],
            },
            CFunction {
                suffix: "encode_arena",
                params: Self::params(&value, &["pp_arena *arena", "pp_bytes *bytes"]),
                runtime: "pp_encode_arena",
                args: &["value", "arena", "bytes"],
            },
            CFunction {
                suffix: "decode",
                params: Self::read_params("const uint8_t *bytes", name),
                runtime: "pp_decode",
                args: &["bytes", "len", "arena", "value"],
            },
            CFunction {
                suffix: "compare",
                params: Self::params(
                    &format!("const {name} *a"),
                    &[&format!("const {name} *b"), "int *order"],
                ),
                runtime: "pp_compare",
                args: &["a", "b", "order"],
            },
        ]
    }

    /// Gets the functions of the JSON of the type with the C `name`.
    fn json_functions(name: &str) -> Vec<CFunction> {
        let value: String = format!("const {name} *value");
        vec![
            CFunction {
                suffix: "write_json",
                params: Self::params(&value, &["char *buffer", "size_t capacity", "size_t *len"]),
                runtime: "pp_write_json",
                args: &["value", "buffer", "capacity", "len"],
            },
            CFunction {
                suffix: "write_json_arena",
                params: Self::params(&value, &["pp_arena *arena", "pp_string *json"]),
                runtime: "pp_write_json_arena",
                args: &["value", "arena", "json"],
            },
            CFunction {
                suffix: "read_json",
                params: Self::read_params("const char *json", name),
                runtime: "pp_read_json",
                args: &["json", "len", "arena", "value"],
            },
        ]
    }

    /// Gets the parameters of the `first` parameter and the `rest`.
    pub(crate) fn params(first: &str, rest: &[&str]) -> Vec<String> {
        let mut params: Vec<String> = vec![first.to_string()];
        params.extend(rest.iter().map(|param: &&str| param.to_string()));
        params
    }

    /// Gets the parameters of a function that reads the `input` to a value of the C `name`.
    fn read_params(input: &str, name: &str) -> Vec<String> {
        Self::params(
            input,
            &["size_t len", "pp_arena *arena", &format!("{name} *value")],
        )
    }
}
