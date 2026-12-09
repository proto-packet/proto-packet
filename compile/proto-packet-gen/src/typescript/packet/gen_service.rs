use crate::Docs;
use crate::typescript::{FileContext, ScriptCode, ScriptExpr};
use proto_packet_tree::{Service, ServiceCall, WithCallName, WithDeprecated, WithTypeName};

/// The doc comment of the property of a class of a service with its implementation.
const SERVICE_DOC: &str = "The implementation of the service.";

impl FileContext<'_> {
    //! Service Types

    /// Writes the interface of the `service` with the `name`, with a method for each call.
    ///
    /// # Note
    /// - A method takes the request & gets the response, or fails with a `pp.ServiceError`.
    pub(crate) fn gen_service_type(
        &mut self,
        code: &mut ScriptCode,
        name: &str,
        service: &Service,
    ) {
        if service.calls().is_empty() {
            code.line(format!("export interface {name} {{}}"));
            return;
        }
        code.open(format!("export interface {name} {{"));
        for (index, call) in service.calls().iter().enumerate() {
            let doc: Vec<String> = ScriptCode::doc_lines(&Docs::of_member(call));
            Self::gen_member_doc(code, index, doc.as_slice());
            self.gen_call_signature(code, call);
        }
        code.close("}");
    }

    /// Writes the signature of the method of the `call`.
    ///
    /// # Note
    /// - The request is on its own line when the signature doesn't fit, like Prettier does.
    fn gen_call_signature(&mut self, code: &mut ScriptCode, call: &ServiceCall) {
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
}

impl FileContext<'_> {
    //! Service Classes

    /// Gets the lines of the doc comment of the class of the `service` with the interface `name`.
    ///
    /// # Note
    /// - The class is deprecated when its service is.
    pub(crate) fn service_class_doc(name: &str, service: &Service) -> Vec<String> {
        let mut doc: Vec<String> = vec![format!(
            "An implementation of {{@link {name}}} as a runtime service."
        )];
        if service.is_deprecated() {
            doc.push(String::default());
            doc.push("@deprecated".to_string());
        }
        doc
    }

    /// Generates the class of the `service` with the interface `name`, without its doc comment.
    ///
    /// # Note
    /// - The class is a service of the runtime, which dispatches each call to an implementation.
    /// - Its name & its calls are the names in the schema, which a transport uses.
    pub(crate) fn gen_service_class(&mut self, name: &str, service: &Service) -> String {
        let class_name: String = self.generator().service_class_name(service);
        let mut code: ScriptCode = ScriptCode::default();
        let head: String = format!("export class {class_name}");
        if self.generator().dialect().is_typed() {
            Self::open_service_class(&mut code, head.as_str());
        } else {
            code.open(format!("{head} {{"));
        }
        self.gen_service_properties(&mut code, name, service);
        code.blank();
        self.gen_service_constructor(&mut code, name, class_name.as_str());
        code.blank();
        self.gen_service_handle(&mut code, service);
        code.close("}");
        code.into()
    }

    /// Opens the class with the `head` that implements the service of the runtime.
    ///
    /// # Note
    /// - The `head` is the start of the declaration. (ex: `export class GreeterService`)
    /// - The `implements` clause is on its own line when the head doesn't fit, like Prettier does.
    fn open_service_class(code: &mut ScriptCode, head: &str) {
        let line: String = format!("{head} implements pp.Service {{");
        if code.fits(line.as_str()) {
            code.open(line);
        } else {
            code.line(head);
            code.level_in();
            code.line("implements pp.Service");
            code.outdent();
            code.open("{");
        }
    }

    /// Writes the constructor of the class with the `class_name` of the interface `name`.
    fn gen_service_constructor(&self, code: &mut ScriptCode, name: &str, class_name: &str) {
        code.doc(&[format!("Creates a new {{@link {class_name}}}.")]);
        let param: String = format!("service{}", self.annotation(format!(": {name}").as_str()));
        code.open(format!("constructor({param}) {{"));
        code.line("this.service = service;");
        code.close("}");
    }

    /// Writes the properties of the class of the `service` with the interface `name`.
    ///
    /// # Note
    /// - The name is the mod path & the type name in the schema. (ex: `services.Greeter`)
    fn gen_service_properties(&self, code: &mut ScriptCode, name: &str, service: &Service) {
        let readonly: &str = if self.generator().dialect().is_typed() {
            "readonly "
        } else {
            ""
        };
        let service_name: String = format!(
            "'{}.{}'",
            self.mod_path().value(),
            service.type_name().value()
        );
        let target: String = format!("{readonly}name{} = ", self.annotation(": string"));
        code.assign(target.as_str(), &ScriptExpr::text(service_name), ";");
        code.blank();
        let calls: Vec<String> = service
            .calls()
            .iter()
            .map(|call: &ServiceCall| format!("'{}'", call.call_name()))
            .collect();
        let target: String = format!(
            "{readonly}calls{} = ",
            self.annotation(": readonly string[]")
        );
        code.array(target.as_str(), calls.as_slice(), ";");
        code.blank();
        code.doc(&[SERVICE_DOC.to_string()]);
        let annotation: String = self.annotation(format!(": {name}").as_str());
        code.line(format!("{readonly}service{annotation};"));
    }

    /// Writes the method of the class of the `service` that handles a call.
    ///
    /// # Note
    /// - A call that the service doesn't have is `NotFound`.
    fn gen_service_handle(&mut self, code: &mut ScriptCode, service: &Service) {
        let is_used: bool = !service.calls().is_empty();
        code.open(format!("async {} {{", self.handle_signature(is_used)));
        let not_found: &str = "throw new pp.ServiceError('NotFound');";
        if is_used {
            code.open("switch (call) {");
            for call in service.calls() {
                self.gen_call_case(code, call);
            }
            code.open("default:");
            code.line(not_found);
            code.outdent();
            code.close("}");
        } else {
            code.line(not_found);
        }
        code.close("}");
    }

    /// Gets the signature of the method that handles a call, whose parameters are `used`.
    ///
    /// # Note
    /// - A service without calls doesn't use the parameters.
    fn handle_signature(&self, is_used: bool) -> String {
        let params: Vec<String> = [
            ("call", ": string"),
            ("format", ": pp.Format"),
            ("request", ": Uint8Array"),
        ]
        .iter()
        .map(|(param, annotation): &(&str, &str)| {
            format!(
                "{}{}",
                Self::param(param, is_used),
                self.annotation(annotation)
            )
        })
        .collect();
        let result: String = self.annotation(": Promise<Uint8Array>");
        format!("handle({}){result}", params.join(", "))
    }

    /// Writes the case of the `call` in the method that handles a call.
    ///
    /// # Note
    /// - The request is decoded & the response encoded in the format of the call.
    fn gen_call_case(&mut self, code: &mut ScriptCode, call: &ServiceCall) {
        code.open(format!("case '{}': {{", call.call_name()));
        let request: String = self.codec(call.request());
        let decode: ScriptExpr =
            ScriptExpr::call("pp.decodeRequest", &[request.as_str(), "format", "request"]);
        let method: String = format!("await this.service.{}", self.generator().call_name(call));
        code.assign(
            "const response = ",
            &ScriptExpr::Call(method, vec![decode]),
            ";",
        );
        let response: String = self.codec(call.response());
        let encode: ScriptExpr = ScriptExpr::call(
            "pp.encodeResponse",
            &[response.as_str(), "format", "response"],
        );
        code.expr("return ", &encode, ";");
        code.close("}");
    }

    /// Writes the declaration of the class with the `class_name` in a declaration file.
    ///
    /// # Note
    /// - The class is of the service with the interface `name`.
    /// - Its doc comment isn't written.
    pub(crate) fn gen_declared_service_class(code: &mut ScriptCode, name: &str, class_name: &str) {
        Self::open_service_class(code, format!("export declare class {class_name}").as_str());
        code.line("readonly name: string;");
        code.blank();
        code.line("readonly calls: readonly string[];");
        code.blank();
        code.doc(&[SERVICE_DOC.to_string()]);
        code.line(format!("readonly service: {name};"));
        code.blank();
        code.doc(&[format!("Creates a new {{@link {class_name}}}.")]);
        code.line(format!("constructor(service: {name});"));
        code.blank();
        code.line(
            "handle(call: string, format: pp.Format, request: Uint8Array): Promise<Uint8Array>;",
        );
        code.close("}");
    }
}
