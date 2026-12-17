# ProtoPacket.AspNetCore

[![License: MIT][license-badge]][license]

This library serves the services of generated ProtoPacket code in C# with ASP.NET Core.

```xml
<PackageReference Include="ProtoPacket.AspNetCore" Version="0.4.0" />
```

It maps a `ServiceRouter` of the [ProtoPacket][runtime] runtime to an endpoint.
It is a separate package, so the runtime has no ASP.NET Core dependency.
The library targets .NET 10.

```csharp
ServiceRouter router = new ServiceRouter(new GreeterService<NoContext>(new MyGreeter()));
app.MapGroup("/api").MapProtoPacket(router).RequireAuthorization();
```

- `MapProtoPacket` maps `/{service}/{call}` with any method, so the router answers each call.
- The router gets the method, the path, the query, every header & the body of the request.
- The path is the call's, without the prefix of a group. (ex: `/services.Greeter/greet`)
- It returns the builder of the endpoint's conventions, like `RequireAuthorization`.
- An exception that the router answers with a `500` is logged as an error.
- Its logger is `ProtoPacket.AspNetCore.ProtoPacketEndpointRouteBuilderExtensions`.

The guide to the runtime is at [protopacket.com](https://protopacket.com/csharp/runtime).

[license-badge]: https://img.shields.io/badge/License-MIT-blue.svg
[license]: https://opensource.org/licenses/MIT
[runtime]: https://www.nuget.org/packages/ProtoPacket
