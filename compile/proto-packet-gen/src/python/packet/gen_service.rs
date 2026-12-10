use crate::python::{ModuleContext, ModuleSections, PyCode, PyExpr, PyType, PythonGenerator};
use proto_packet_tree::{Service, ServiceCall, TypeDec, TypeTag, WithCallName, WithTypeName};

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
    //! Gen Service

    /// Adds the code of the `service` to the `sections`.
    ///
    /// # Note
    /// - A service is an abstract class with an async method for each call.
    /// - A wrapper of an implementation is a service of the runtime, so a transport can serve it.
    pub(crate) fn gen_service(
        &self,
        context: &ModuleContext<'_>,
        sections: &mut ModuleSections,
        service: &Service,
        type_dec: &TypeDec,
    ) {
        let class: String = self.class_name(service);
        let calls: Vec<CallPlan<'_>> = service
            .calls()
            .iter()
            .map(|call: &ServiceCall| self.call_plan(context, sections, class.as_str(), call))
            .collect();
        sections
            .classes
            .push(self.service_class(context, &class, &calls, type_dec));
        let name: String = format!("{}.{}", context.mod_path(), service.type_name());
        sections
            .classes
            .push(self.service_wrapper_class(service, &class, &name, &calls));
    }

    /// Gets the plan of the `call` of the service with the `class` name.
    ///
    /// # Note
    /// - A codec created by a call is added to the constants of the `sections`, by a name.
    /// - A request & a response are in no type, so they have every level.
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
    /// - A service without calls is a plain class, since an abstract class has abstract methods.
    fn service_class(
        &self,
        context: &ModuleContext<'_>,
        class: &str,
        calls: &[CallPlan<'_>],
        type_dec: &TypeDec,
    ) -> PyCode {
        let base: &str = if calls.is_empty() { "" } else { "(abc.ABC)" };
        let mut code: PyCode = PyCode::default();
        code.block(
            format!("class {class}{base}:").as_str(),
            |code: &mut PyCode| {
                self.add_type_docs(code, type_dec);
                code.blank();
                code.line("__slots__ = ()");
                for call in calls {
                    code.blank();
                    self.gen_call_method(code, context, call);
                }
            },
        );
        code
    }

    /// Adds the abstract async method of the `call` to the `code`.
    ///
    /// # Note
    /// - A method without docs has `...` as its body.
    fn gen_call_method(&self, code: &mut PyCode, context: &ModuleContext<'_>, call: &CallPlan<'_>) {
        let docs: Vec<String> = self.member_doc_lines(call.call);
        let body: &str = if docs.is_empty() { " ..." } else { "" };
        let request: PyType = self.native_type(context, call.call.request());
        let response: PyType = self.native_type(context, call.call.response());
        let params: Vec<String> = vec!["self".to_string(), format!("request: {}", request.flat())];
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
    /// - The `name` is the mod path & the type name in the schema, so a rename doesn't change it.
    fn service_wrapper_class(
        &self,
        service: &Service,
        class: &str,
        name: &str,
        calls: &[CallPlan<'_>],
    ) -> PyCode {
        let wrapper: String = self.service_wrapper_name(service);
        let mut code: PyCode = PyCode::default();
        code.line("@dataclasses.dataclass(frozen=True, slots=True)");
        code.block(
            format!("class {wrapper}(pp.Service):").as_str(),
            |code: &mut PyCode| {
                let docs: String = format!("An implementation of `{class}` as a runtime service.");
                self.add_made_class_docs(code, docs, service);
                code.blank();
                code.line(format!("NAME = \"{name}\""));
                code.assign("CALLS", &self.calls_tuple(calls));
                code.blank();
                code.line(format!("service: {class}"));
                code.docstring(&["The implementation of the service.".to_string()]);
                code.blank();
                self.gen_service_handle(code, calls);
            },
        );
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
    /// - A call that the service doesn't have is `NOT_FOUND`.
    fn gen_service_handle(&self, code: &mut PyCode, calls: &[CallPlan<'_>]) {
        let params: Vec<String> = ["self", "call: str", "format: pp.Format", "request: bytes"]
            .iter()
            .map(|param: &&str| param.to_string())
            .collect();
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
    /// - The request is decoded, & the response is encoded, in the format of the call.
    fn handle_call(&self, call: &CallPlan<'_>) -> PyExpr {
        PyExpr::call(
            "pps.handle_call",
            vec![
                PyExpr::atom(format!("self.service.{}", call.method)),
                PyExpr::atom(call.request.as_str()),
                PyExpr::atom(call.response.as_str()),
                PyExpr::atom("format"),
                PyExpr::atom("request"),
            ],
        )
    }
}
