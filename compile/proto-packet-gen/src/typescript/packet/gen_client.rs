use crate::typescript::{ClientCode, FileContext, ScriptCode, ScriptExpr};
use proto_packet_tree::{Service, ServiceCall, SubService, WithCallName, WithDeprecated};

impl FileContext<'_> {
    //! Service Clients

    /// Generates the client of the `service` with the interface `name`.
    ///
    /// # Note
    /// - The client makes each call through a transport of the runtime, in the format of the transport.
    /// - Its transport is a private field, so no call or sub-service can be named like it.
    /// - A service without calls has no client, unless one of its sub-services has one.
    pub(crate) fn gen_service_client(
        &mut self,
        name: &str,
        service: &Service,
    ) -> Option<ClientCode> {
        if !self.clients().has_client(service) {
            return None;
        }
        let client_name: String = self.generator().service_client_name(service);
        let doc: Vec<String> = Self::client_doc(name, service);
        let mut class: ScriptCode = ScriptCode::default();
        class.doc(doc.as_slice());
        class.open(format!("export class {client_name} {{"));
        let field: String = if self.generator().dialect().is_typed() {
            "readonly #transport: pp.Transport;".to_string()
        } else {
            "#transport;".to_string()
        };
        class.line(field);
        class.blank();
        class.doc(&[Self::client_constructor_doc(client_name.as_str())]);
        let annotation: String = self.annotation(": pp.Transport");
        class.open(format!("constructor(transport{annotation}) {{"));
        class.line("this.#transport = transport;");
        class.close("}");
        for sub_service in self.clients().sub_services(service) {
            class.blank();
            self.gen_client_sub_service(&mut class, sub_service);
        }
        for call in service.calls() {
            class.blank();
            self.gen_client_call(&mut class, service, call);
        }
        class.close("}");
        let mut declaration: ScriptCode = ScriptCode::default();
        declaration.doc(doc.as_slice());
        self.gen_declared_client(&mut declaration, client_name.as_str(), service);
        Some(ClientCode {
            class: class.into(),
            declaration: declaration.into(),
        })
    }

    /// Gets the lines of the doc comment of the client of the `service` with the interface `name`.
    ///
    /// # Note
    /// - The client is deprecated when its service is.
    fn client_doc(name: &str, service: &Service) -> Vec<String> {
        let mut doc: Vec<String> = vec![format!(
            "A client of {{@link {name}}}, which makes its calls through a transport."
        )];
        if service.is_deprecated() {
            doc.push(String::default());
            doc.push("@deprecated".to_string());
        }
        doc
    }

    /// Gets the doc comment of the constructor of the client with the `client_name`.
    fn client_constructor_doc(client_name: &str) -> String {
        format!("Creates a new {{@link {client_name}}}.")
    }

    /// Gets the lines of the doc comment of the getter of the client of the `sub_service`.
    ///
    /// # Note
    /// - The getter is deprecated when its sub-service is.
    fn client_sub_service_doc(sub_service: &SubService) -> Vec<String> {
        let mut doc: Vec<String> = vec![format!(
            "Gets the client of the `{}` sub-service.",
            sub_service.call_name()
        )];
        if sub_service.is_deprecated() {
            doc.push(String::default());
            doc.push("@deprecated".to_string());
        }
        doc
    }

    /// Gets the lines of the doc comment of the method of the client that makes the `call`.
    ///
    /// # Note
    /// - The method is deprecated when its call is.
    fn client_call_doc(call: &ServiceCall) -> Vec<String> {
        let mut doc: Vec<String> = vec![format!("Makes the `{}` call.", call.call_name())];
        if call.is_deprecated() {
            doc.push(String::default());
            doc.push("@deprecated".to_string());
        }
        doc
    }

    /// Writes the getter of the client that gets the client of the `sub_service`.
    ///
    /// # Note
    /// - The client of the sub-service has the same transport.
    fn gen_client_sub_service(&mut self, code: &mut ScriptCode, sub_service: &SubService) {
        code.doc(Self::client_sub_service_doc(sub_service).as_slice());
        let getter: String = self.generator().call_name(sub_service);
        let client: String = self.named_client(sub_service.service_name().to_ref());
        let result: String = self.annotation(format!(": {client}").as_str());
        code.open(format!("get {getter}(){result} {{"));
        code.line(format!("return new {client}(this.#transport);"));
        code.close("}");
    }

    /// Writes the method of the client of the `service` that makes the `call`.
    ///
    /// # Note
    /// - The method encodes the request, makes the call through the transport and decodes the
    ///   response.
    /// - The request and the response are in the format of the transport.
    /// - A request that can't be encoded is an `InvalidRequest` error.
    /// - A response that can't be decoded is an `InvalidResponse` error.
    fn gen_client_call(&mut self, code: &mut ScriptCode, service: &Service, call: &ServiceCall) {
        code.doc(Self::client_call_doc(call).as_slice());
        let method: String = self.generator().call_name(call);
        let request_type: String = self.native_type(call.request());
        let response_type: String = self.native_type(call.response());
        let request: String = format!(
            "request{}",
            self.annotation(format!(": {request_type}").as_str())
        );
        let response: String = self.annotation(format!(": Promise<{response_type}>").as_str());
        let line: String = format!("async {method}({request}){response} {{");
        if code.fits(line.as_str()) {
            code.open(line);
        } else {
            code.open(format!("async {method}("));
            code.line(format!("{request},"));
            code.reopen(format!("){response} {{"));
        }
        code.line("const format = pp.transportFormat(this.#transport);");
        let request_codec: String = self.codec(call.request());
        let encode: ScriptExpr = ScriptExpr::call(
            "pp.encodeClientRequest",
            &[request_codec.as_str(), "format", "request"],
        );
        let args: Vec<ScriptExpr> = vec![
            ScriptExpr::text(self.service_name(service)),
            ScriptExpr::text(format!("'{}'", call.call_name())),
            encode,
        ];
        let transport: ScriptExpr =
            ScriptExpr::Call("await this.#transport.call".to_string(), args);
        code.assign("const response = ", &transport, ";");
        let response_codec: String = self.codec(call.response());
        let decode: ScriptExpr = ScriptExpr::call(
            "pp.decodeClientResponse",
            &[response_codec.as_str(), "format", "response"],
        );
        code.expr("return ", &decode, ";");
        code.close("}");
    }

    /// Writes the declaration of the client with the `client_name` of the `service`, without its doc comment.
    fn gen_declared_client(&mut self, code: &mut ScriptCode, client_name: &str, service: &Service) {
        code.open(format!("export declare class {client_name} {{"));
        code.doc(&[Self::client_constructor_doc(client_name)]);
        code.line("constructor(transport: pp.Transport);");
        for sub_service in self.clients().sub_services(service) {
            code.blank();
            code.doc(Self::client_sub_service_doc(sub_service).as_slice());
            let getter: String = self.generator().call_name(sub_service);
            let client: String = self.named_client(sub_service.service_name().to_ref());
            code.line(format!("get {getter}(): {client};"));
        }
        for call in service.calls() {
            code.blank();
            code.doc(Self::client_call_doc(call).as_slice());
            let method: String = self.generator().call_name(call);
            let request: String = format!("request: {}", self.native_type(call.request()));
            let response: String = format!("Promise<{}>", self.native_type(call.response()));
            let line: String = format!("{method}({request}): {response};");
            if code.fits(line.as_str()) {
                code.line(line);
            } else {
                code.open(format!("{method}("));
                code.line(format!("{request},"));
                code.close(format!("): {response};"));
            }
        }
        code.close("}");
    }
}
