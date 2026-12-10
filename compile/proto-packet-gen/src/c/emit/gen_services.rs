use crate::c::{CCall, CContext, CGenerator, CTypeDec};

impl CGenerator {
    //! Constants

    /// The suffixes of the global names of a service, after its C name & a `_`.
    ///
    /// # Note
    /// - The info, its calls & the function that calls them are in the source file.
    pub(crate) const SERVICE_SUFFIXES: [&'static str; 5] =
        ["info", "calls", "call", "service", "handle"];
}

impl CGenerator {
    //! Service Header

    /// Writes the C struct of the `service`, & its functions that call the runtime.
    ///
    /// # Note
    /// - The C struct is an implementation: its state, & the function of each call.
    /// - It holds only pointers, so it goes after the other C structs.
    pub(crate) fn write_service(
        &self,
        context: &CContext<'_>,
        service: &CTypeDec<'_>,
        code: &mut String,
    ) {
        let name: &str = context.type_dec_name(service);
        code.push('\n');
        self.write_type_doc(service, code);
        code.push_str(&format!("typedef struct {name} {{\n"));
        let doc: String = "The state of the implementation, which each call gets.".to_string();
        self.write_doc(code, 1, &[doc]);
        code.push_str(&format!("{}void *state;\n", Self::INDENT));
        for call in context.calls(service.type_dec) {
            self.write_call_member(context, &call, code);
        }
        code.push_str(&format!("}} {name};\n\n"));
        let info: String = format!("extern const pp_service_info {name}_info");
        self.write_declaration(code, 0, info.as_str(), ";");
        self.write_service_function(name, code);
        self.write_handle_function(name, code);
    }

    /// Writes the member of the C struct of a service that is the function of the `call`.
    ///
    /// # Note
    /// - A blank line goes before each call with a doc, since the state is before the calls.
    fn write_call_member(&self, context: &CContext<'_>, call: &CCall<'_>, code: &mut String) {
        let lines: Vec<String> = self.doc_lines(&call.docs);
        if !lines.is_empty() {
            code.push('\n');
            self.write_doc(code, 1, &lines);
        }
        let request: String = format!("const {}", context.declare(&call.request, "*request"));
        let response: String = context.declare(&call.response, "*response");
        let params: Vec<String> = Self::params(
            "void *state",
            &[
                "void *context",
                request.as_str(),
                "pp_arena *arena",
                response.as_str(),
                "pp_service_error *error",
            ],
        );
        let head: String = format!("pp_error (*{})(", call.member);
        self.write_list(code, 1, head.as_str(), &params, ");", false);
    }

    /// Writes the function that gets an implementation of the service with the C `name` as a
    /// service of the runtime.
    fn write_service_function(&self, name: &str, code: &mut String) {
        code.push('\n');
        let head: String = format!("static inline pp_service {name}_service(");
        let params: Vec<String> = vec![format!("const {name} *service")];
        self.write_list(code, 0, head.as_str(), &params, ") {", false);
        self.write_runtime_service(name, "result", code);
        code.push_str(&format!("{}return result;\n}}\n", Self::INDENT));
    }

    /// Writes the function that handles a call of an implementation of the service with the C
    /// `name`.
    fn write_handle_function(&self, name: &str, code: &mut String) {
        code.push('\n');
        let head: String = format!("static inline pp_error {name}_handle(");
        let params: Vec<String> = Self::params(
            &format!("const {name} *service"),
            &[
                "void *context",
                "const char *call",
                "pp_format format",
                "const uint8_t *request",
                "size_t len",
                "pp_arena *arena",
                "pp_bytes *response",
                "pp_service_error *error",
            ],
        );
        self.write_list(code, 0, head.as_str(), &params, ") {", false);
        self.write_runtime_service(name, "runtime", code);
        let args: Vec<String> = Self::params(
            "&runtime",
            &[
                "context", "call", "format", "request", "len", "arena", "response", "error",
            ],
        );
        self.write_list(code, 1, "return pp_service_handle(", &args, ");", false);
        code.push_str("}\n");
    }

    /// Writes the `pp_service` `variable` of the implementation `service` of the service with the
    /// C `name`.
    fn write_runtime_service(&self, name: &str, variable: &str, code: &mut String) {
        let head: String = format!("pp_service {variable} = {{");
        let items: Vec<String> = vec![format!("&{name}_info"), "service".to_string()];
        self.write_list(code, 1, head.as_str(), &items, "};", true);
    }
}

impl CGenerator {
    //! Service Source

    /// Writes the `pp_service_info` of the `service`, with its calls & the function that calls them.
    ///
    /// # Note
    /// - A service without calls has neither, & gets `NULL`s.
    pub(crate) fn write_service_info(
        &self,
        context: &CContext<'_>,
        service: &CTypeDec<'_>,
        code: &mut String,
    ) {
        let name: &str = context.type_dec_name(service);
        let calls: Vec<CCall<'_>> = context.calls(service.type_dec);
        let function: String = if calls.is_empty() {
            "NULL".to_string()
        } else {
            self.write_call_function(name, &calls, code)
        };
        let entries: Vec<Vec<String>> = calls
            .iter()
            .map(|call: &CCall<'_>| {
                vec![
                    self.string_literal(call.name.value()),
                    format!("&{}", context.descriptor(&call.request)),
                    format!("&{}", context.descriptor(&call.response)),
                ]
            })
            .collect();
        let array: String = self.write_entries(code, name, "pp_service_call", "calls", &entries);
        let items: Vec<String> = vec![
            self.string_literal(service.schema_name().as_str()),
            calls.len().to_string(),
            array,
            function,
        ];
        code.push('\n');
        let head: String = format!("const pp_service_info {name}_info = {{");
        self.write_list(code, 0, head.as_str(), &items, "};", true);
    }

    /// Writes the function that calls the `calls` of an implementation of the service with the C
    /// `name`, & gets its name.
    ///
    /// # Note
    /// - A call whose function is `NULL` is `NotImplemented`.
    fn write_call_function(&self, name: &str, calls: &[CCall<'_>], code: &mut String) -> String {
        let function: String = format!("{name}_call");
        let params: Vec<String> = Self::params(
            "const void *implementation",
            &[
                "void *context",
                "size_t index",
                "const void *request",
                "pp_arena *arena",
                "void *response",
                "pp_service_error *error",
            ],
        );
        code.push('\n');
        let head: String = format!("static pp_error {function}(");
        self.write_list(code, 0, head.as_str(), &params, ") {", false);
        let service: String = format!("const {name} *service = implementation");
        self.write_declaration(code, 1, service.as_str(), ";");
        let [one, two, three] = [1, 2, 3].map(|level: usize| Self::INDENT.repeat(level));
        let args: Vec<String> = Self::params(
            "service->state",
            &["context", "request", "arena", "response", "error"],
        );
        code.push_str(&format!("{one}switch (index) {{\n"));
        for (index, call) in calls.iter().enumerate() {
            let member: &str = call.member.as_str();
            code.push_str(&format!("{two}case {index}:\n"));
            code.push_str(&format!("{three}if (service->{member} == NULL) {{\n"));
            code.push_str(&format!("{three}{one}break;\n{three}}}\n"));
            let head: String = format!("return service->{member}(");
            self.write_list(code, 3, head.as_str(), &args, ");", false);
        }
        code.push_str(&format!("{two}default:\n{three}break;\n{one}}}\n"));
        code.push_str(&format!(
            "{one}return pp_service_fail(error, PP_REASON_NOT_IMPLEMENTED, NULL);\n}}\n"
        ));
        function
    }
}
