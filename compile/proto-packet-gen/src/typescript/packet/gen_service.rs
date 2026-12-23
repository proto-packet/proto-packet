use crate::typescript::{FileContext, ScriptCode, ScriptExpr};
use crate::{Docs, escape};
use proto_packet_tree::{Service, ServiceCall, WithCallName, WithDeprecated, WithTypeName};

/// The doc comment of the property of a class of a service with its implementation.
const SERVICE_DOC: &str = "The implementation of the service.";

/// The doc comment of the type parameter of the context of a service.
const CONTEXT_DOC: &str =
    "The context of a call, which the transport gives it. (ex: the user who made it)";

/// The name of the type parameter of the context of a service, unless a type it uses has it.
const CONTEXT_PARAM: &str = "C";

impl FileContext<'_> {
    //! Service Types

    /// Gets the name of the type parameter of the context of the `service` with the interface `name`.
    ///
    /// # Note
    /// - The name gets a trailing `_` while the interface or a type of a call has it. (ex: `C_`)
    pub(crate) fn context_param(&mut self, name: &str, service: &Service) -> String {
        let mut types: Vec<String> = vec![name.to_string()];
        for call in service.calls() {
            types.push(self.native_type(call.request()));
            types.push(self.native_type(call.response()));
        }
        let mut param: String = CONTEXT_PARAM.to_string();
        while types
            .iter()
            .any(|native: &String| Self::uses(native.as_str(), param.as_str()))
        {
            param = escape(param.as_str(), true);
        }
        param
    }

    /// Gets the type of an implementation of the `service` with the interface `name`. (ex: `Greeter<C>`)
    ///
    /// # Note
    /// - An interface without calls doesn't use the `context`, so it has no type parameter.
    pub(crate) fn implementation_type(name: &str, context: &str, service: &Service) -> String {
        if service.calls().is_empty() {
            name.to_string()
        } else {
            format!("{name}<{context}>")
        }
    }

    /// Gets the lines of the doc comment of the interface of the `service` with the `docs`.
    ///
    /// # Note
    /// - The type parameter of the `context` is after the schema text, and before `@deprecated`.
    pub(crate) fn service_doc(docs: &Docs, context: &str, service: &Service) -> Vec<String> {
        let mut doc: Vec<String> = ScriptCode::doc_lines(docs);
        if service.calls().is_empty() {
            return doc;
        }
        let index: usize = if docs.is_deprecated() {
            doc.len() - 1
        } else {
            doc.push(String::default());
            doc.len()
        };
        doc.insert(index, format!("@typeParam {context} - {CONTEXT_DOC}"));
        doc
    }

    /// Writes the interface of the `service` with the `name`, with a method for each call.
    ///
    /// # Note
    /// - A method takes the `context` of its call and the request, and gets the response.
    /// - It fails with a `pp.ServiceError`.
    /// - The context is `void` by default, for a service without authorization.
    pub(crate) fn gen_service_type(
        &mut self,
        code: &mut ScriptCode,
        name: &str,
        context: &str,
        service: &Service,
    ) {
        if service.calls().is_empty() {
            code.line(format!("export interface {name} {{}}"));
            return;
        }
        code.open(format!("export interface {name}<{context} = void> {{"));
        for (index, call) in service.calls().iter().enumerate() {
            let doc: Vec<String> = ScriptCode::doc_lines(&Docs::of_member(call));
            Self::gen_member_doc(code, index, doc.as_slice());
            self.gen_call_signature(code, context, call);
        }
        code.close("}");
    }

    /// Writes the signature of the method of the `call`, with the `context` type parameter.
    ///
    /// # Note
    /// - The parameters are on their own lines when the signature doesn't fit, like Prettier does.
    fn gen_call_signature(&mut self, code: &mut ScriptCode, context: &str, call: &ServiceCall) {
        let method: String = self.generator().call_name(call);
        let context: String = format!("context: {context}");
        let request: String = format!("request: {}", self.native_type(call.request()));
        let response: String = format!("Promise<{}>", self.native_type(call.response()));
        let line: String = format!("{method}({context}, {request}): {response};");
        if code.fits(line.as_str()) {
            code.line(line);
        } else {
            code.open(format!("{method}("));
            code.line(format!("{context},"));
            code.line(format!("{request},"));
            code.close(format!("): {response};"));
        }
    }
}

impl FileContext<'_> {
    //! Service Classes

    /// Gets the string of the name of the `service`, which is its mod path and its type name in the
    /// schema.
    ///
    /// # Note
    /// - A transport uses the name. (ex: `'services.Greeter'`)
    pub(crate) fn service_name(&self, service: &Service) -> String {
        format!(
            "'{}.{}'",
            self.mod_path().value(),
            service.type_name().value()
        )
    }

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
    /// - Its name and its calls are the names in the schema, which a transport uses.
    /// - It has the `context` type parameter of the interface.
    pub(crate) fn gen_service_class(
        &mut self,
        name: &str,
        context: &str,
        service: &Service,
    ) -> String {
        let class_name: String = self.generator().service_class_name(service);
        let implementation: String = Self::implementation_type(name, context, service);
        let mut code: ScriptCode = ScriptCode::default();
        if self.generator().dialect().is_typed() {
            let head: String = format!("export class {class_name}<{context} = void>");
            Self::open_service_class(&mut code, head.as_str(), context);
        } else {
            code.open(format!("export class {class_name} {{"));
        }
        self.gen_service_properties(&mut code, implementation.as_str(), service);
        code.blank();
        self.gen_service_constructor(&mut code, implementation.as_str(), class_name.as_str());
        code.blank();
        self.gen_service_handle(&mut code, context, service);
        code.close("}");
        code.into()
    }

    /// Opens the class with the `head` that implements the service of the runtime with the `context`.
    ///
    /// # Note
    /// - The `head` is the start of the declaration. (ex: `export class GreeterService<C = void>`)
    /// - The `implements` clause is on its own line when the head doesn't fit, like Prettier does.
    fn open_service_class(code: &mut ScriptCode, head: &str, context: &str) {
        let implements: String = format!("implements pp.Service<{context}>");
        let line: String = format!("{head} {implements} {{");
        if code.fits(line.as_str()) {
            code.open(line);
        } else {
            code.line(head);
            code.level_in();
            code.line(implements);
            code.outdent();
            code.open("{");
        }
    }

    /// Writes the constructor of the class with the `class_name`, of the `implementation` type.
    fn gen_service_constructor(
        &self,
        code: &mut ScriptCode,
        implementation: &str,
        class_name: &str,
    ) {
        code.doc(&[format!("Creates a new {{@link {class_name}}}.")]);
        let annotation: String = self.annotation(format!(": {implementation}").as_str());
        let param: String = format!("service{annotation}");
        code.open(format!("constructor({param}) {{"));
        code.line("this.service = service;");
        code.close("}");
    }

    /// Writes the properties of the class of the `service`, of the `implementation` type.
    ///
    /// # Note
    /// - The name is the mod path and the type name in the schema. (ex: `services.Greeter`)
    /// - The `implementation` is the interface with the context. (ex: `Greeter<C>`)
    fn gen_service_properties(
        &self,
        code: &mut ScriptCode,
        implementation: &str,
        service: &Service,
    ) {
        let readonly: &str = if self.generator().dialect().is_typed() {
            "readonly "
        } else {
            ""
        };
        let target: String = format!("{readonly}name{} = ", self.annotation(": string"));
        code.assign(
            target.as_str(),
            &ScriptExpr::text(self.service_name(service)),
            ";",
        );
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
        let annotation: String = self.annotation(format!(": {implementation}").as_str());
        code.line(format!("{readonly}service{annotation};"));
    }

    /// Writes the method of the class of the `service` that handles a call with its `context`.
    ///
    /// # Note
    /// - A call that the service doesn't have is `NotFound`.
    fn gen_service_handle(&mut self, code: &mut ScriptCode, context: &str, service: &Service) {
        let is_used: bool = !service.calls().is_empty();
        let signature: String = self.handle_signature(context, is_used);
        code.open(format!("async {signature} {{"));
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
    /// - The type of the context is the `context` type parameter.
    /// - A service without calls doesn't use the parameters.
    fn handle_signature(&self, context: &str, is_used: bool) -> String {
        let context: String = format!(": {context}");
        let params: Vec<String> = [
            ("context", context.as_str()),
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
    /// - The request is decoded and the response encoded in the format of the call.
    /// - The context of the call is passed on as it is.
    fn gen_call_case(&mut self, code: &mut ScriptCode, call: &ServiceCall) {
        code.open(format!("case '{}': {{", call.call_name()));
        let request: String = self.codec(call.request());
        let decode: ScriptExpr =
            ScriptExpr::call("pp.decodeRequest", &[request.as_str(), "format", "request"]);
        let method: String = format!("await this.service.{}", self.generator().call_name(call));
        code.assign(
            "const response = ",
            &ScriptExpr::Call(method, vec![ScriptExpr::text("context"), decode]),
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
    /// - The class has the `context` type parameter, and an implementation of the `implementation`
    ///   type.
    /// - Its doc comment isn't written.
    pub(crate) fn gen_declared_service_class(
        code: &mut ScriptCode,
        implementation: &str,
        context: &str,
        class_name: &str,
    ) {
        let head: String = format!("export declare class {class_name}<{context} = void>");
        Self::open_service_class(code, head.as_str(), context);
        code.line("readonly name: string;");
        code.blank();
        code.line("readonly calls: readonly string[];");
        code.blank();
        code.doc(&[SERVICE_DOC.to_string()]);
        code.line(format!("readonly service: {implementation};"));
        code.blank();
        code.doc(&[format!("Creates a new {{@link {class_name}}}.")]);
        code.line(format!("constructor(service: {implementation});"));
        code.blank();
        code.line(format!(
            "handle(context: {context}, call: string, format: pp.Format, request: Uint8Array): Promise<Uint8Array>;"
        ));
        code.close("}");
    }
}
