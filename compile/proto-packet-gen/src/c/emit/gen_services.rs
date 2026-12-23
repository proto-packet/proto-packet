use crate::c::{CCall, CContext, CGenerator, CTypeDec};
use proto_packet_tree::{SubService, WithCallName, WithDeprecated};

impl CGenerator {
    //! Constants

    /// The suffixes of the global names of a service, after its C name and a `_`.
    ///
    /// # Note
    /// - The info, its calls and the function that calls them are in the source file.
    pub(crate) const SERVICE_SUFFIXES: [&'static str; 5] =
        ["info", "calls", "call", "service", "handle"];
}

impl CGenerator {
    //! Service Header

    /// Writes the C struct of the `service`, and its functions that call the runtime.
    ///
    /// # Note
    /// - The C struct is an implementation, with its state and the function of each call.
    /// - It holds only pointers, so it goes after the other C structs.
    /// - A client makes the calls through a transport of the runtime.
    /// - A service without calls has no client, unless one of its sub-services has one.
    pub(crate) fn write_service(
        &self,
        context: &CContext<'_>,
        service: &CTypeDec<'_>,
        code: &mut String,
    ) {
        let name: &str = context.type_dec_name(service);
        let calls: Vec<CCall<'_>> = context.calls(service.type_dec);
        code.push('\n');
        self.write_type_doc(service, code);
        code.push_str(&format!("typedef struct {name} {{\n"));
        let doc: String = "The state of the implementation, which each call gets.".to_string();
        self.write_doc(code, 1, &[doc]);
        code.push_str(&format!("{}void *state;\n", Self::INDENT));
        for call in &calls {
            self.write_call_member(context, call, code);
        }
        code.push_str(&format!("}} {name};\n\n"));
        let info: String = format!("extern const pp_service_info {name}_info");
        self.write_declaration(code, 0, info.as_str(), ";");
        self.write_service_function(name, code);
        self.write_handle_function(name, code);
        if !calls.is_empty() || !context.sub_services(service.type_dec).is_empty() {
            self.write_client(context, service, &calls, code);
        }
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
    //! Client

    /// Gets the C name of the client of the service with the C `name`. (ex: `app_GreeterClient`)
    pub(crate) fn client_name(name: &str) -> String {
        format!("{name}Client")
    }

    /// Gets the name of the function that makes the `call` of the service with the C `name`.
    pub(crate) fn client_function_name(name: &str, call: &CCall<'_>) -> String {
        format!("{}_{}", Self::client_name(name), call.member)
    }

    /// Gets the name of the function that gets the client of the `sub_service` of the service with
    /// the C `name`.
    pub(crate) fn sub_service_function_name(name: &str, sub_service: &SubService) -> String {
        let ident: &str = Self::LANGUAGE.call_name(sub_service);
        format!("{}_{ident}", Self::client_name(name))
    }

    /// Writes the client of the `service` with the `calls`.
    ///
    /// # Note
    /// - The client is a C struct of its transport.
    /// - It has a function for each sub-service and each call.
    /// - A call is in the format of the transport.
    fn write_client(
        &self,
        context: &CContext<'_>,
        service: &CTypeDec<'_>,
        calls: &[CCall<'_>],
        code: &mut String,
    ) {
        let name: &str = context.type_dec_name(service);
        let client: String = Self::client_name(name);
        let doc: String = format!(
            "A client of `{}`, which makes its calls through a transport.",
            service.schema_name()
        );
        code.push('\n');
        self.write_doc(
            code,
            0,
            &Self::client_doc(doc, service.type_dec.is_deprecated()),
        );
        code.push_str(&format!("typedef struct {client} {{\n"));
        code.push_str(&format!("{}pp_transport transport;\n", Self::INDENT));
        code.push_str(&format!("}} {client};\n"));
        for sub_service in context.sub_services(service.type_dec) {
            self.write_sub_service_function(context, name, sub_service, code);
        }
        for (index, call) in calls.iter().enumerate() {
            self.write_client_function(context, name, index, call, code);
        }
    }

    /// Writes the function that gets the client of the `sub_service` of the service with the C
    /// `name`.
    ///
    /// # Note
    /// - The client of the sub-service has the same transport.
    fn write_sub_service_function(
        &self,
        context: &CContext<'_>,
        name: &str,
        sub_service: &SubService,
        code: &mut String,
    ) {
        let doc: String = format!(
            "Gets the client of the `{}` sub-service.",
            sub_service.call_name()
        );
        code.push('\n');
        self.write_doc(code, 0, &Self::client_doc(doc, sub_service.is_deprecated()));
        let result: String =
            Self::client_name(context.type_name(sub_service.service_name().value()));
        let function: String = Self::sub_service_function_name(name, sub_service);
        let param: String = format!("const {} *client", Self::client_name(name));
        self.write_function_head(code, result.as_str(), function.as_str(), &[param]);
        for line in [
            format!("{result} sub_client;"),
            "sub_client.transport = client->transport;".to_string(),
            "return sub_client;".to_string(),
        ] {
            code.push_str(&format!("{}{line}\n", Self::INDENT));
        }
        code.push_str("}\n");
    }

    /// Writes the function that makes the `call` with the `index` of the service with the C `name`.
    fn write_client_function(
        &self,
        context: &CContext<'_>,
        name: &str,
        index: usize,
        call: &CCall<'_>,
        code: &mut String,
    ) {
        let doc: String = format!("Makes the `{}` call.", call.name.value());
        code.push('\n');
        self.write_doc(code, 0, &Self::client_doc(doc, call.docs.is_deprecated()));
        let request: String = format!("const {}", context.declare(&call.request, "*request"));
        let response: String = context.declare(&call.response, "*response");
        let params: Vec<String> = Self::params(
            &format!("const {} *client", Self::client_name(name)),
            &[
                request.as_str(),
                "pp_arena *arena",
                response.as_str(),
                "pp_client_error *error",
            ],
        );
        let function: String = Self::client_function_name(name, call);
        self.write_function_head(code, "pp_error", function.as_str(), &params);
        let args: Vec<String> = Self::params(
            "&client->transport",
            &[
                &format!("&{name}_info"),
                &index.to_string(),
                "request",
                "arena",
                "response",
                "error",
            ],
        );
        self.write_list(code, 1, "return pp_client_call(", &args, ");", false);
        code.push_str("}\n");
    }

    /// Writes the head of the inline `function` of a client with the `params`, which returns the
    /// `result`.
    ///
    /// # Note
    /// - The `result` is on a line of its own when the name of the function doesn't fit after it.
    fn write_function_head(
        &self,
        code: &mut String,
        result: &str,
        function: &str,
        params: &[String],
    ) {
        let mut head: String = format!("static inline {result} {function}(");
        if head.chars().count() > Self::LINE_LEN {
            code.push_str(&format!("static inline {result}\n"));
            head = format!("{function}(");
        }
        self.write_list(code, 0, head.as_str(), params, ") {", false);
    }

    /// Gets the lines of the doc of a part of a client, with the `text` and a deprecated note.
    fn client_doc(text: String, is_deprecated: bool) -> Vec<String> {
        let mut lines: Vec<String> = vec![text];
        if is_deprecated {
            lines.push(String::default());
            lines.push("@deprecated".to_string());
        }
        lines
    }
}

impl CGenerator {
    //! Service Source

    /// Writes the `pp_service_info` of the `service`, with its calls and the function that calls
    /// them.
    ///
    /// # Note
    /// - A service without calls has neither, and gets `NULL`s.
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
    /// `name`, and gets its name.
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
