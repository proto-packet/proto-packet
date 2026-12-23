use crate::escape;
use crate::python::{ModuleContext, ModuleSections, PyCode, PyExpr, PyType, PythonGenerator};
use proto_packet_tree::{
    Service, ServiceCall, SubService, TypeDec, TypeTag, WithCallName, WithTypeName,
};

/// The plan of a call of a service.
#[derive(Debug)]
struct CallPlan<'a> {
    /// The call.
    call: &'a ServiceCall,

    /// The name of the method.
    method: String,

    /// The code of the codec of the request, which is never split.
    request: String,

    /// The code of the codec of the response, which is never split.
    response: String,
}

impl PythonGenerator {
    //! Constants

    /// The type parameter of a service, which is the type of the context of its calls.
    const CONTEXT_PARAM: &str = "C";
}

impl PythonGenerator {
    //! Gen Service

    /// Adds the code of the `service` to the `sections`.
    ///
    /// # Note
    /// - A service is an abstract class with an async method for each call.
    /// - It is generic in the type of the context of a call, which each method gets.
    /// - A wrapper of an implementation is a service of the runtime, so a transport can serve it.
    /// - A client makes the calls through a transport of the runtime.
    /// - A service without calls has no client, unless one of its sub-services has one.
    pub(crate) fn gen_service(
        &self,
        context: &ModuleContext<'_>,
        sections: &mut ModuleSections,
        service: &Service,
        type_dec: &TypeDec,
    ) {
        let class: String = self.class_name(service);
        let param: String = self.context_param(context);
        let calls: Vec<CallPlan<'_>> = service
            .calls()
            .iter()
            .map(|call: &ServiceCall| self.call_plan(context, sections, class.as_str(), call))
            .collect();
        sections
            .classes
            .push(self.service_class(context, &class, &param, &calls, type_dec));
        let name: String = format!("{}.{}", context.mod_path(), service.type_name());
        sections
            .classes
            .push(self.service_wrapper_class(service, &class, &param, &name, &calls));
        if context.clients().has_client(service) {
            sections
                .classes
                .push(self.service_client_class(context, service, &class, &name, &calls));
        }
    }

    /// Gets the type parameter of the services of the module of the `context`. (ex: `C`)
    ///
    /// # Note
    /// - A type of the module named like it would be hidden by it, so it gets a trailing `_`.
    fn context_param(&self, context: &ModuleContext<'_>) -> String {
        let is_class: bool = context
            .schema_file()
            .type_decs()
            .iter()
            .any(|type_dec: &TypeDec| self.class_name(type_dec) == Self::CONTEXT_PARAM);
        escape(Self::CONTEXT_PARAM, is_class)
    }

    /// Gets the plan of the `call` of the service with the `class` name.
    ///
    /// # Note
    /// - A codec created by a call is added to the constants of the `sections`, by a name.
    /// - A request and a response are in no type, so they have every level.
    fn call_plan<'a>(
        &self,
        context: &ModuleContext<'_>,
        sections: &mut ModuleSections,
        class: &str,
        call: &'a ServiceCall,
    ) -> CallPlan<'a> {
        let method: String = self.call_method(call);
        let request_name: String = format!("{method}_request");
        let response_name: String = format!("{method}_response");
        let request: &TypeTag = call.request();
        let response: &TypeTag = call.response();
        CallPlan {
            call,
            request: self.field_codec(context, sections, class, &request_name, request, false),
            response: self.field_codec(context, sections, class, &response_name, response, false),
            method,
        }
    }

    /// Gets the abstract class with the `class` name, with a method for each of the `calls`.
    ///
    /// # Note
    /// - The class is generic in the type `param` of the context of a call.
    /// - A service without calls is a plain class, since an abstract class has abstract methods.
    fn service_class(
        &self,
        context: &ModuleContext<'_>,
        class: &str,
        param: &str,
        calls: &[CallPlan<'_>],
        type_dec: &TypeDec,
    ) -> PyCode {
        let name: String = format!("{class}[{param}]");
        let mut code: PyCode = PyCode::default();
        if calls.is_empty() {
            code.line(format!("class {name}:"));
        } else {
            code.class_header(name.as_str(), &["abc.ABC".to_string()]);
        }
        code.indent();
        self.add_type_docs(&mut code, type_dec);
        code.blank();
        code.line("__slots__ = ()");
        for call in calls {
            code.blank();
            self.gen_call_method(&mut code, context, param, call);
        }
        code.dedent();
        code
    }

    /// Adds the abstract async method of the `call` to the `code`.
    ///
    /// # Note
    /// - The method gets the context of the call, of the type `param`, and then the request.
    /// - A method without docs has `...` as its body.
    fn gen_call_method(
        &self,
        code: &mut PyCode,
        context: &ModuleContext<'_>,
        param: &str,
        call: &CallPlan<'_>,
    ) {
        let docs: Vec<String> = self.member_doc_lines(call.call);
        let body: &str = if docs.is_empty() { " ..." } else { "" };
        let request: PyType = self.native_type(context, call.call.request());
        let response: PyType = self.native_type(context, call.call.response());
        let params: Vec<String> = vec![
            "self".to_string(),
            format!("context: {param}"),
            format!("request: {}", request.flat()),
        ];
        code.line("@abc.abstractmethod");
        code.header(
            format!("async def {}", call.method).as_str(),
            &params,
            format!(" -> {}:{body}", response.flat()).as_str(),
        );
        code.indent();
        code.docstring(&docs);
        code.dedent();
    }
}

impl PythonGenerator {
    //! Wrapper

    /// Gets the class that wraps an implementation of the `service` with the `class` name.
    ///
    /// # Note
    /// - The wrapper is the runtime service with the `name`. (ex: `services.Greeter`)
    /// - The `name` is the mod path and the type name in the schema, so a rename doesn't change it.
    /// - The wrapper is generic in the type `param` of the context, like the service.
    fn service_wrapper_class(
        &self,
        service: &Service,
        class: &str,
        param: &str,
        name: &str,
        calls: &[CallPlan<'_>],
    ) -> PyCode {
        let wrapper: String = self.service_wrapper_name(service);
        let mut code: PyCode = PyCode::default();
        code.line("@dataclasses.dataclass(frozen=True, slots=True)");
        code.class_header(
            format!("{wrapper}[{param}]").as_str(),
            &[format!("pp.Service[{param}]")],
        );
        code.indent();
        let docs: String = format!("An implementation of `{class}` as a runtime service.");
        self.add_made_class_docs(&mut code, docs, service);
        code.blank();
        code.line(format!("NAME = \"{name}\""));
        code.assign("CALLS", &self.calls_tuple(calls));
        code.blank();
        code.line(format!("service: {class}[{param}]"));
        code.docstring(&["The implementation of the service.".to_string()]);
        code.blank();
        self.gen_service_handle(&mut code, param, calls);
        code.dedent();
        code
    }

    /// Gets the tuple of the names of the `calls` in the schema.
    fn calls_tuple(&self, calls: &[CallPlan<'_>]) -> PyExpr {
        let names: Vec<PyExpr> = calls
            .iter()
            .map(|call: &CallPlan<'_>| PyExpr::atom(format!("\"{}\"", call.call.call_name())))
            .collect();
        match names.as_slice() {
            [name] => PyExpr::atom(format!("({},)", name.flat())),
            _ => PyExpr::call("", names),
        }
    }

    /// Adds the method of the wrapper that handles a call of the `calls`.
    ///
    /// # Note
    /// - The context of the call is of the type `param`.
    /// - A call that the service doesn't have is `NOT_FOUND`.
    fn gen_service_handle(&self, code: &mut PyCode, param: &str, calls: &[CallPlan<'_>]) {
        let params: Vec<String> = vec![
            "self".to_string(),
            format!("context: {param}"),
            "call: str".to_string(),
            "format: pp.Format".to_string(),
            "request: bytes".to_string(),
        ];
        code.header("async def handle", &params, " -> bytes:");
        code.indent();
        let not_found: &str = "raise pp.ServiceError(pp.ServiceErrorReason.NOT_FOUND)";
        if calls.is_empty() {
            code.line(not_found);
        } else {
            code.block("match call:", |code: &mut PyCode| {
                for call in calls {
                    let case: String = format!("case \"{}\":", call.call.call_name());
                    code.block(case.as_str(), |code: &mut PyCode| {
                        code.statement("return await ", &self.handle_call(call), "");
                    });
                }
                code.block("case _:", |code: &mut PyCode| code.line(not_found));
            });
        }
        code.dedent();
    }

    /// Gets the code that handles the `call` with the method of the implementation.
    ///
    /// # Note
    /// - The method gets the context of the call.
    /// - The request is decoded, and the response is encoded, in the format of the call.
    fn handle_call(&self, call: &CallPlan<'_>) -> PyExpr {
        PyExpr::call(
            "pps.handle_call",
            vec![
                PyExpr::atom(format!("self.service.{}", call.method)),
                PyExpr::atom(call.request.as_str()),
                PyExpr::atom(call.response.as_str()),
                PyExpr::atom("context"),
                PyExpr::atom("format"),
                PyExpr::atom("request"),
            ],
        )
    }
}

impl PythonGenerator {
    //! Client

    /// Gets the client class of the `service`, with a method for each of the `calls`.
    ///
    /// # Note
    /// - Its docs name the service class with the `class` name.
    /// - The client makes each call through a transport of the runtime, in the format of the transport.
    /// - A call is made to the runtime service with the `name`. (ex: `services.Greeter`)
    fn service_client_class(
        &self,
        context: &ModuleContext<'_>,
        service: &Service,
        class: &str,
        name: &str,
        calls: &[CallPlan<'_>],
    ) -> PyCode {
        let client: String = self.service_client_name(service);
        let mut code: PyCode = PyCode::default();
        code.line("@dataclasses.dataclass(frozen=True, slots=True)");
        code.line(format!("class {client}:"));
        code.indent();
        let docs: String =
            format!("A client of `{class}`, which makes its calls through a transport.");
        self.add_made_class_docs(&mut code, docs, service);
        code.blank();
        code.line("transport: pp.Transport");
        code.docstring(&["The transport of the calls.".to_string()]);
        for sub_service in context.clients().sub_services(service) {
            code.blank();
            self.gen_client_sub_service(&mut code, context, sub_service);
        }
        for call in calls {
            code.blank();
            self.gen_client_call(&mut code, context, name, call);
        }
        code.dedent();
        code
    }

    /// Adds the property of the client that gets the client of the `sub_service`.
    ///
    /// # Note
    /// - The client of the sub-service has the same transport.
    /// - A deprecated sub-service has a deprecated property.
    fn gen_client_sub_service(
        &self,
        code: &mut PyCode,
        context: &ModuleContext<'_>,
        sub_service: &SubService,
    ) {
        let client: String = context.client_ref(sub_service.service_name());
        code.line("@property");
        code.method_header(
            self.sub_service_property(sub_service).as_str(),
            None,
            &PyType::name(client.as_str()),
            ":",
        );
        code.indent();
        let docs: String = format!(
            "Gets the client of the `{}` sub-service.",
            sub_service.call_name()
        );
        self.add_made_class_docs(code, docs, sub_service);
        let value: PyExpr = PyExpr::call(client.as_str(), vec![PyExpr::atom("self.transport")]);
        code.statement("return ", &value, "");
        code.dedent();
    }

    /// Adds the async method of the client that makes the `call` of the service with the `name`.
    ///
    /// # Note
    /// - The method takes the request, and gets the response.
    /// - The request and the response are in the format of the transport.
    /// - A deprecated call has a deprecated method.
    fn gen_client_call(
        &self,
        code: &mut PyCode,
        context: &ModuleContext<'_>,
        name: &str,
        call: &CallPlan<'_>,
    ) {
        let request: PyType = self.native_type(context, call.call.request());
        let response: PyType = self.native_type(context, call.call.response());
        let params: Vec<String> = vec!["self".to_string(), format!("request: {}", request.flat())];
        code.header(
            format!("async def {}", call.method).as_str(),
            &params,
            format!(" -> {}:", response.flat()).as_str(),
        );
        code.indent();
        let docs: String = format!("Makes the `{}` call.", call.call.call_name());
        self.add_made_class_docs(code, docs, call.call);
        let make_call: PyExpr = PyExpr::call(
            "pps.make_call",
            vec![
                PyExpr::atom("self.transport"),
                PyExpr::atom(format!("\"{name}\"")),
                PyExpr::atom(format!("\"{}\"", call.call.call_name())),
                PyExpr::atom(call.request.as_str()),
                PyExpr::atom(call.response.as_str()),
                PyExpr::atom("request"),
            ],
        );
        code.statement("return await ", &make_call, "");
        code.dedent();
    }
}
