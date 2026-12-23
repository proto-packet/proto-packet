use crate::go::packet::gen_members::{DEPRECATED, doc_lines};
use crate::go::{Dec, GoCode, GoFile, GoNames};
use proto_packet_tree::{
    QualifiedName, QualifiedNameRef, Service, ServiceCall, SubService, TypeTag, WithCallName,
    WithDeprecated, WithTypeName,
};

impl GoFile<'_> {
    //! Service

    /// Writes the service, with its wrapper and its client.
    ///
    /// # Note
    /// - The wrapper serves an implementation, and the client makes the calls through a transport.
    /// - A service without calls has no client, unless one of its sub-services has one.
    pub(crate) fn gen_service(&self, code: &mut GoCode, service: &Service) {
        let type_name: String = GoNames.type_name(service);
        let wrapper: String = GoNames.service_wrapper_name(type_name.as_str());
        self.gen_service_interface(code, type_name.as_str(), service);
        self.gen_service_wrapper(code, type_name.as_str(), wrapper.as_str(), service);
        self.gen_service_names(code, wrapper.as_str(), service);
        self.gen_service_handle(code, wrapper.as_str(), service);
        if self.context().clients().has_client(service) {
            self.gen_service_client(code, type_name.as_str(), service);
        }
    }

    /// Writes the interface, with a method for each call.
    ///
    /// # Note
    /// - A method takes the context of the call and the request, and gets the response or an error.
    /// - The doc comment of a method starts with its name, and its deprecated note is last.
    fn gen_service_interface(&self, code: &mut GoCode, type_name: &str, service: &Service) {
        code.open(format!("type {type_name} interface {{").as_str());
        for (index, call) in service.calls().iter().enumerate() {
            if index > 0 {
                code.blank();
            }
            let method: String = GoNames.call_name(call);
            let docs: Vec<String> = doc_lines(call);
            code.line(format!("// {method} handles the call `{}`.", call.call_name()).as_str());
            if !docs.is_empty() {
                code.line("//");
            }
            code.comments(docs.as_slice());
            code.line(
                format!(
                    "{method}(ctx context.Context, request {}) ({}, error)",
                    self.go_type(call.request()),
                    self.go_type(call.response())
                )
                .as_str(),
            );
        }
        code.close();
    }

    /// Writes the wrapper of an implementation of the interface, and the fn that creates it.
    fn gen_service_wrapper(
        &self,
        code: &mut GoCode,
        type_name: &str,
        wrapper: &str,
        service: &Service,
    ) {
        let constructor: String = GoNames.service_constructor_name(type_name);
        let docs: String = format!(
            "// {wrapper} is an implementation of [{type_name}] as a [protopacket.Service]."
        );
        code.blank();
        code.line(docs.as_str());
        self.gen_deprecated(code, service.is_deprecated());
        code.open(format!("type {wrapper} struct {{").as_str());
        code.line(format!("impl {type_name}").as_str());
        code.close();
        code.blank();
        code.line(format!("// {constructor} creates a new [{wrapper}].").as_str());
        self.gen_deprecated(code, service.is_deprecated());
        code.open(format!("func {constructor}(impl {type_name}) *{wrapper} {{").as_str());
        code.line(format!("return &{wrapper}{{impl: impl}}").as_str());
        code.close();
    }

    /// Writes the deprecated note of a doc comment, if the element `is_deprecated`.
    fn gen_deprecated(&self, code: &mut GoCode, is_deprecated: bool) {
        if is_deprecated {
            code.line("//");
            code.line(format!("// {DEPRECATED}").as_str());
        }
    }

    /// Writes the methods of the wrapper with the name of the service and the names of its calls.
    ///
    /// # Note
    /// - The name of the service and of its calls are the names in the schema, in any language.
    fn gen_service_names(&self, code: &mut GoCode, wrapper: &str, service: &Service) {
        let name: QualifiedName =
            QualifiedName::from_parts(self.mod_path().to_ref(), service.type_name());
        code.blank();
        code.line("// Name gets the name of the service.");
        code.open(format!("func (s *{wrapper}) Name() string {{").as_str());
        code.line(format!("return \"{name}\"").as_str());
        code.close();
        let calls: Vec<String> = service
            .calls()
            .iter()
            .map(|call: &ServiceCall| format!("\"{}\"", call.call_name()))
            .collect();
        code.blank();
        code.line("// Calls gets the names of the calls.");
        code.open(format!("func (s *{wrapper}) Calls() []string {{").as_str());
        if calls.is_empty() {
            code.line("return nil");
        } else {
            code.line(format!("return []string{{{}}}", calls.join(", ")).as_str());
        }
        code.close();
    }
}

impl GoFile<'_> {
    //! Service Handle

    /// Writes the method of the wrapper that handles a call.
    ///
    /// # Note
    /// - A call that the service doesn't have is `NotFound`.
    fn gen_service_handle(&self, code: &mut GoCode, wrapper: &str, service: &Service) {
        code.blank();
        code.line(
            "// Handle handles the call with the request in the format. \
             Gets the response in that format.",
        );
        code.open(format!("func (s *{wrapper}) Handle(").as_str());
        code.line("ctx context.Context,");
        code.line("call string,");
        code.line("format protopacket.Format,");
        code.line("request []byte,");
        code.reopen(") ([]byte, error) {");
        if !service.calls().is_empty() {
            code.line("switch call {");
            for call in service.calls() {
                self.gen_call_case(code, call);
            }
            code.line("}");
        }
        code.line("return nil, &protopacket.ServiceError{Reason: protopacket.ReasonNotFound}");
        code.close();
    }

    /// Writes the case of the switch of the calls that handles the `call`.
    ///
    /// # Note
    /// - The request is decoded, the implementation is called, and the response is encoded.
    /// - An error of the implementation is returned as it is.
    fn gen_call_case(&self, code: &mut GoCode, call: &ServiceCall) {
        code.open(format!("case \"{}\":", call.call_name()).as_str());
        code.line(format!("var req {}", self.go_type(call.request())).as_str());
        self.gen_call_decode(code, call.request());
        code.open("if err != nil {");
        code.line("return nil, err");
        code.close();
        let method: String = GoNames.call_name(call);
        code.line(format!("resp, err := s.impl.{method}(ctx, req)").as_str());
        code.open("if err != nil {");
        code.line("return nil, err");
        code.close();
        self.gen_call_encode(code, call.response());
        code.end_case();
    }

    /// Writes the decoding of the request of the `request` type into `req`, in either format.
    ///
    /// # Note
    /// - The request is a value of its own, with all the levels.
    fn gen_call_decode(&self, code: &mut GoCode, request: &TypeTag) {
        let dec: Dec<'_> = Dec {
            fail: "return ",
            levels: "protopacket.MaxLevels",
        };
        code.start_fn();
        code.open("err := protopacket.DecodeRequest(format, request, func(b []byte) error {");
        self.decode(code, request, "b", "req", dec, false);
        code.line("return nil");
        code.start_fn();
        code.reopen("}, func(r *protopacket.JSONReader) {");
        self.read_json(code, request, "req");
        code.close_with("})");
    }

    /// Writes the encoding of `resp` of the `response` type, in either format.
    fn gen_call_encode(&self, code: &mut GoCode, response: &TypeTag) {
        code.start_fn();
        code.open("return protopacket.EncodeResponse(format, func(e *protopacket.Encoder) {");
        self.encode(code, response, "resp");
        code.start_fn();
        code.reopen("}, func(w *protopacket.JSONWriter) {");
        self.write_json(code, response, "resp");
        code.close_with("})");
    }
}

impl GoFile<'_> {
    //! Service Client

    /// Writes the client of the service, and the fn that creates it.
    ///
    /// # Note
    /// - The transport is an unexported field, so the method of a call never clashes with it.
    fn gen_service_client(&self, code: &mut GoCode, type_name: &str, service: &Service) {
        let client: String = GoNames.service_client_name(type_name);
        let constructor: String = GoNames.service_client_constructor_name(type_name);
        let docs: String = format!(
            "// {client} is a client of [{type_name}], which makes its calls through a transport \
             in its format."
        );
        code.blank();
        code.line(docs.as_str());
        self.gen_deprecated(code, service.is_deprecated());
        code.open(format!("type {client} struct {{").as_str());
        code.line("transport protopacket.Transport");
        code.close();
        code.blank();
        code.line(format!("// {constructor} creates a new [{client}].").as_str());
        self.gen_deprecated(code, service.is_deprecated());
        code.open(
            format!("func {constructor}(transport protopacket.Transport) *{client} {{").as_str(),
        );
        code.line(format!("return &{client}{{transport: transport}}").as_str());
        code.close();
        for sub_service in self.context().clients().sub_services(service) {
            self.gen_client_sub_service(code, client.as_str(), sub_service);
        }
        let name: QualifiedName =
            QualifiedName::from_parts(self.mod_path().to_ref(), service.type_name());
        for call in service.calls() {
            self.gen_client_call(code, client.as_str(), &name, call);
        }
    }

    /// Writes the method of the client that gets the client of the `sub_service`.
    ///
    /// # Note
    /// - The client of the sub-service has the same transport.
    fn gen_client_sub_service(&self, code: &mut GoCode, client: &str, sub_service: &SubService) {
        let method: String = GoNames.call_name(sub_service);
        let service: QualifiedNameRef<'_> = sub_service.service_name().to_ref();
        let type_name: &str = self.context().named(service).name.as_str();
        let result: String = self.qualify(service, GoNames.service_client_name(type_name).as_str());
        let constructor: String = GoNames.service_client_constructor_name(type_name);
        let constructor: String = self.qualify(service, constructor.as_str());
        code.blank();
        code.line(
            format!(
                "// {method} gets the client of the sub-service `{}`.",
                sub_service.call_name()
            )
            .as_str(),
        );
        self.gen_deprecated(code, sub_service.is_deprecated());
        code.open(format!("func (c *{client}) {method}() *{result} {{").as_str());
        code.line(format!("return {constructor}(c.transport)").as_str());
        code.close();
    }

    /// Writes the method of the client that makes the `call` of the service with the `name`.
    ///
    /// # Note
    /// - The method is named like the method of the interface, and takes the same parameters.
    /// - The runtime encodes the request, and makes the call through the transport.
    /// - The request and the response are in the format of the transport, binary or JSON.
    /// - The response is decoded with all the levels.
    fn gen_client_call(
        &self,
        code: &mut GoCode,
        client: &str,
        name: &QualifiedName,
        call: &ServiceCall,
    ) {
        let method: String = GoNames.call_name(call);
        let response: String = self.go_type(call.response());
        code.blank();
        code.line(format!("// {method} makes the call `{}`.", call.call_name()).as_str());
        self.gen_deprecated(code, call.is_deprecated());
        code.open(
            format!(
                "func (c *{client}) {method}(ctx context.Context, request {}) ({response}, error) {{",
                self.go_type(call.request())
            )
            .as_str(),
        );
        code.open("return protopacket.MakeCall(");
        code.line("ctx,");
        code.line("c.transport,");
        code.line(format!("\"{name}\",").as_str());
        code.line(format!("\"{}\",", call.call_name()).as_str());
        code.start_fn();
        code.open("func(e *protopacket.Encoder) {");
        self.encode(code, call.request(), "request");
        code.close_with("},");
        code.start_fn();
        code.open("func(w *protopacket.JSONWriter) {");
        self.write_json(code, call.request(), "request");
        code.close_with("},");
        let dec: Dec<'_> = Dec {
            fail: "return ",
            levels: "protopacket.MaxLevels",
        };
        code.start_fn();
        code.open(format!("func(b []byte, resp *{response}) error {{").as_str());
        self.decode(code, call.response(), "b", "(*resp)", dec, false);
        code.line("return nil");
        code.close_with("},");
        code.start_fn();
        code.open(format!("func(r *protopacket.JSONReader, resp *{response}) {{").as_str());
        self.read_json(code, call.response(), "(*resp)");
        code.close_with("},");
        code.close_with(")");
        code.close();
    }
}
