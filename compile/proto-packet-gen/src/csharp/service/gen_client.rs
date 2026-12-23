use crate::csharp::{CSharpContext, CSharpGenerator};
use code_gen::WithStatements;
use code_gen::csharp::{
    Access, Class, Constructor, Function, Modifier, Property, Signature, WithAccess, WithComments,
    WithConstructors, WithFunctions, WithModifiers, WithProperties, WithVarParams,
};
use proto_packet_tree::{
    QualifiedNameRef, Service, ServiceCall, SubService, WithCallName, WithDeprecated,
};

impl CSharpGenerator {
    //! Constants

    /// The comment of a deprecated client or method.
    const DEPRECATED: &str = " <para>Deprecated.</para>";

    /// The property of a client with its transport.
    pub(crate) const TRANSPORT: &str = "Transport";
}

impl CSharpGenerator {
    //! Client

    /// Generates the client of the `service` with the linked `name`.
    ///
    /// # Note
    /// - The client makes each call through a transport of the runtime, in the format of the transport.
    /// - Its methods are named like those of the interface with the C# `interface_ident`.
    /// - No method is named like the transport, since each ends with `Async`.
    pub(crate) fn gen_service_client(
        &self,
        context: &CSharpContext,
        name: QualifiedNameRef<'_>,
        service: &Service,
        interface_ident: &str,
    ) -> Class {
        let client_ident: String = self.client_ident(self.type_ident(service));
        let transport: String = format!("{}.ITransport", Self::SERVICES);
        let mut client: Class = Class::from(client_ident.as_str()).with_comment(format!(
            " A client of <see cref=\"{interface_ident}{{{}}}\"/>, which makes its calls through \
             a transport.",
            Self::CONTEXT
        ));
        if service.is_deprecated() {
            client.add_comment(Self::DEPRECATED);
        }
        client = client
            .with_access(Access::Public)
            .with_modifier(Modifier::Sealed)
            .with_constructor(
                Constructor::from(client_ident.as_str())
                    .with_comment(format!(
                        " Creates a new <see cref=\"{client_ident}\"/> of the \
                         <paramref name=\"transport\"/>."
                    ))
                    .with_access(Access::Public)
                    .with_param(("transport", transport.as_str()))
                    .with_semi("global::System.ArgumentNullException.ThrowIfNull(transport)")
                    .with_semi(format!("{} = transport", Self::TRANSPORT)),
            )
            .with_property(
                Property::from((Self::TRANSPORT, transport.as_str()))
                    .with_comment(" Gets the transport of the calls.")
                    .with_access(Access::Public),
            );
        for sub_service in context.clients().sub_services(service) {
            client.add_property(self.gen_client_sub_service(
                context,
                sub_service,
                client_ident.as_str(),
            ));
        }
        for call in service.calls() {
            client.add_function(self.gen_client_call(context, name, call, interface_ident));
        }
        client
    }

    /// Generates the property of the client with the `client_ident` that gets the client of the
    /// `sub_service`.
    ///
    /// # Note
    /// - The client of the sub-service has the same transport.
    fn gen_client_sub_service(
        &self,
        context: &CSharpContext,
        sub_service: &SubService,
        client_ident: &str,
    ) -> Property {
        let name: QualifiedNameRef<'_> = sub_service.service_name().to_ref();
        let client: String =
            context.path_beside(name, self.client_ident(context.type_ident(name)).as_str());
        let ident: String = self.sub_service_ident(sub_service, client_ident);
        let mut property: Property =
            Property::from((ident, client.as_str())).with_comment(format!(
                " Gets the client of the <c>{}</c> sub-service.",
                sub_service.call_name()
            ));
        if sub_service.is_deprecated() {
            property.add_comment(Self::DEPRECATED);
            self.add_obsolete(&mut property, true);
        }
        property
            .with_access(Access::Public)
            .with_expression(format!("new {client}({})", Self::TRANSPORT))
    }

    /// Generates the method of the client that makes the `call` of the service with the `name`.
    ///
    /// # Note
    /// - The request and the response are in the format of the transport.
    /// - A request that can't be encoded is an `InvalidRequest` error.
    /// - A response that can't be decoded is an `InvalidResponse` error.
    fn gen_client_call(
        &self,
        context: &CSharpContext,
        name: QualifiedNameRef<'_>,
        call: &ServiceCall,
        interface_ident: &str,
    ) -> Function {
        let types: [String; 4] = [
            context.type_of(call.request()),
            context.codec_of(call.request()),
            context.type_of(call.response()),
            context.codec_of(call.response()),
        ];
        let signature: Signature = Signature::from(self.call_ident(call, interface_ident))
            .with_param(("request", types[0].as_str()))
            .with_param(("cancellationToken", Self::CANCELLATION_TOKEN))
            .with_result(format!("global::System.Threading.Tasks.Task<{}>", types[2]));
        let mut function: Function = Function::from(signature)
            .with_comment(format!(" Makes the <c>{}</c> call.", call.call_name()));
        if call.is_deprecated() {
            function.add_comment(Self::DEPRECATED);
            self.add_obsolete(&mut function, true);
        }
        function.with_access(Access::Public).with_semi(format!(
            "return {}.ClientCalls.CallAsync<{}>({}, \"{name}\", \"{}\", request, \
                 cancellationToken)",
            Self::SERVICES,
            types.join(", "),
            Self::TRANSPORT,
            call.call_name()
        ))
    }
}
