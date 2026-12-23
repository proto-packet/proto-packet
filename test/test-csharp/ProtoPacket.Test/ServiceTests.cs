using System;
using System.Buffers.Binary;
using System.Collections.Generic;
using System.Globalization;
using System.Net;
using System.Net.Http;
using System.Net.Http.Headers;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using ProtoPacket.Codecs;
using ProtoPacket.Services;
using ProtoPacket.Test.Enums.Colors;
using ProtoPacket.Test.Services;
using ProtoPacket.Test.Structs.Nested;
using ProtoPacket.Test.SubServices;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the generated services, their calls in each format and their HTTP routes.
/// </summary>
public class ServiceTests
{
    /// <summary>
    /// Gets each vector of a call.
    /// </summary>
    public static TheoryData<string, string, string, string, string?, int> Vectors =>
        Support.Vectors.Services();

    [Fact]
    public void HasNamesAndCalls()
    {
        GreeterService<NoContext> greeter = new GreeterService<NoContext>(new TestGreeter());
        Assert.Equal("services.Greeter", greeter.Name);
        string[] calls = ["greet", "step", "color", "sum"];
        Assert.Equal(calls, greeter.Calls);
        NamesService<NoContext> names = new NamesService<NoContext>(new TestNames());
        Assert.Equal("services.Names", names.Name);
        calls = ["type", "self", "handle", "new"];
        Assert.Equal(calls, names.Calls);
        SilentService<NoContext> silent = new SilentService<NoContext>(new TestSilent());
        Assert.Equal("services.Silent", silent.Name);
        Assert.Empty(silent.Calls);
    }

    [Fact]
    public async Task HandlesCalls()
    {
        GreeterService<NoContext> service = new GreeterService<NoContext>(new TestGreeter());

        byte[] request = new GreetRequest { Name = "Ada" }.Encode();
        byte[] response = await Handle(service, "greet", request);
        Assert.Equal("Hello, Ada!", GreetResponse.Decode(response).Greeting);

        byte[] point = [1, 0, 0, 0, 2, 0, 0, 0];
        response = await Handle(service, "step", point);
        Assert.Equal(new Point { X = 2, Y = 3 }, Point.Decode(response));

        // a response is any type, like a request: an optional enum is its tag number, or zero
        byte[] green = [2, 0];
        Assert.Equal(green, await Handle(service, "color", green));
        byte[] none = [0, 0];
        Assert.Equal(none, await Handle(service, "color", none));

        // a list is its elements
        byte[] numbers = [1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0];
        byte[] sum = [6, 0, 0, 0, 0, 0, 0, 0];
        Assert.Equal(sum, await Handle(service, "sum", numbers));
    }

    [Fact]
    public async Task FailsCalls()
    {
        GreeterService<NoContext> service = new GreeterService<NoContext>(new TestGreeter());

        // a call the service doesn't have, which is case-sensitive and isn't a reserved name
        string[] missing = ["missing", "Greet", "farewell"];
        foreach (string call in missing)
        {
            ServiceException notFound = await Fail(Handle(service, call, []));
            Assert.Equal(ServiceErrorReason.NotFound, notFound.Reason);
            Assert.Null(notFound.Detail);
        }

        // a request that isn't valid for the call, with the reason it isn't as the detail
        byte[] truncated = [1, 2, 3];
        ServiceException error = await Fail(Handle(service, "step", truncated));
        Assert.Equal(ServiceErrorReason.BadRequest, error.Reason);
        Assert.Equal("expected 8 bytes, got 3", error.Detail);
        Assert.IsType<PacketException>(error.InnerException);
        byte[] invalid = [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0xFF];
        error = await Fail(Handle(service, "greet", invalid));
        Assert.Equal(ServiceErrorReason.BadRequest, error.Reason);

        // an error of the call itself
        error = await Fail(Handle(service, "greet", new GreetRequest().Encode()));
        Assert.Equal(ServiceErrorReason.BadRequest, error.Reason);
        Assert.Null(error.Detail);

        SilentService<NoContext> silent = new SilentService<NoContext>(new TestSilent());
        error = await Fail(Handle(silent, "anything", []));
        Assert.Equal(ServiceErrorReason.NotFound, error.Reason);

        // any other exception of the call is thrown as it is
        NamesService<NoContext> broken = new NamesService<NoContext>(new BrokenNames());
        byte[] one = [1, 0, 0, 0];
        InvalidOperationException exception =
            await Assert.ThrowsAsync<InvalidOperationException>(() => Handle(broken, "type", one));
        Assert.Equal("broken", exception.Message);
    }

    [Theory]
    [InlineData("greet", "{\"name\":\"Ada\"}", "{\"greeting\":\"Hello, Ada!\"}")]
    [InlineData("step", "{\"x\":1,\"y\":2}", "{\"x\":2,\"y\":3}")]
    [InlineData("color", "2", "\"Green\"")]
    [InlineData("color", "0", "null")]
    [InlineData("sum", "[1,2,3]", "\"6\"")]
    public async Task HandlesJsonCalls(string call, string request, string response)
    {
        // the request and the response are in their JSON text, where a `u64` is text
        GreeterService<NoContext> service = new GreeterService<NoContext>(new TestGreeter());
        byte[] found = await service.HandleAsync(
            default, call, Format.Json, Encoding.UTF8.GetBytes(request), CancellationToken.None);
        Assert.Equal(response, Encoding.UTF8.GetString(found));
    }

    [Theory]
    [InlineData("step", "{\"x\":1}")]
    [InlineData("sum", "{")]
    [InlineData("sum", "[1,2,3] 4")]
    public async Task FailsJsonCalls(string call, string request)
    {
        // a request that isn't a value of the type
        GreeterService<NoContext> service = new GreeterService<NoContext>(new TestGreeter());
        Task<byte[]> response = service.HandleAsync(
            default, call, Format.Json, Encoding.UTF8.GetBytes(request), CancellationToken.None);
        Assert.Equal(ServiceErrorReason.BadRequest, (await Fail(response)).Reason);
    }

    [Fact]
    public void ReadsJsonFloats()
    {
        // a float is read as the nearest one, so it reads back from the JSON it is written as
        double value = 6.55e78;
        byte[] json = ServiceCalls.EncodeResponse<double, F64Codec>(Format.Json, value);
        Assert.Equal(value, ServiceCalls.DecodeRequest<double, F64Codec>(Format.Json, json));
    }

    [Fact]
    public void ReadsFormats()
    {
        Assert.Equal(Format.Binary, default(Format));
        foreach (Format format in Enum.GetValues<Format>())
        {
            Assert.Equal(format, Format.FromName(format.Name));
            Assert.Equal(format, Format.FromMediaType(format.MediaType));
        }
        Assert.Equal("json", Format.Json.Name);
        Assert.Equal("application/octet-stream", Format.Binary.MediaType);
        Assert.Null(Format.FromName("yml"));
        Assert.Null(Format.FromName("JSON"));
        Assert.Equal(Format.Json, Format.FromMediaType("Application/JSON; charset=utf-8"));
        Assert.Equal(Format.Json, Format.FromMediaType(" application/json ;"));
        Assert.Null(Format.FromMediaType("text/plain"));

        // a format that isn't a case isn't supported
        Format other = (Format)2;
        ServiceException error = Assert.Throws<ServiceException>(
            () => ServiceCalls.DecodeRequest<uint, U32Codec>(other, [1, 0, 0, 0]));
        Assert.Equal(ServiceErrorReason.UnsupportedMediaType, error.Reason);
        error = Assert.Throws<ServiceException>(
            () => ServiceCalls.EncodeResponse<uint, U32Codec>(other, 1));
        Assert.Equal(ServiceErrorReason.UnsupportedMediaType, error.Reason);
    }

    [Theory]
    [InlineData(ServiceErrorReason.BadRequest, 400, "Bad Request")]
    [InlineData(ServiceErrorReason.Unauthorized, 401, "Unauthorized")]
    [InlineData(ServiceErrorReason.Forbidden, 403, "Forbidden")]
    [InlineData(ServiceErrorReason.NotFound, 404, "Not Found")]
    [InlineData(ServiceErrorReason.MethodNotAllowed, 405, "Method Not Allowed")]
    [InlineData(ServiceErrorReason.RequestTimeout, 408, "Request Timeout")]
    [InlineData(ServiceErrorReason.Conflict, 409, "Conflict")]
    [InlineData(ServiceErrorReason.UnsupportedMediaType, 415, "Unsupported Media Type")]
    [InlineData(ServiceErrorReason.TooManyRequests, 429, "Too Many Requests")]
    [InlineData(ServiceErrorReason.InternalServerError, 500, "Internal Server Error")]
    [InlineData(ServiceErrorReason.NotImplemented, 501, "Not Implemented")]
    [InlineData(ServiceErrorReason.BadGateway, 502, "Bad Gateway")]
    [InlineData(ServiceErrorReason.ServiceUnavailable, 503, "Service Unavailable")]
    [InlineData(ServiceErrorReason.GatewayTimeout, 504, "Gateway Timeout")]
    public async Task HasErrorReasons(ServiceErrorReason reason, int code, string phrase)
    {
        // each reason is an HTTP status, which it is shown as and answered with
        using HttpResponseMessage status = new HttpResponseMessage((HttpStatusCode)code);
        Assert.Equal(status.ReasonPhrase, phrase);
        Assert.Equal(code, reason.StatusCode);
        Assert.Equal(phrase, reason.ReasonPhrase);
        Assert.Equal($"{code} {phrase}", reason.Text);
        Assert.Equal(reason, ServiceErrorReason.FromStatusCode(code));

        // a detail says more than the reason
        Assert.Equal($"{code} {phrase}", new ServiceException(reason).Message);
        ServiceException error = new ServiceException(reason, "why");
        Assert.Equal($"{code} {phrase}: why", error.Message);
        ServiceRouter router = new ServiceRouter(new FailingService(error));
        HttpReply reply = await Post(router, "/tests.Failing/fail", []);
        Assert.Equal(code, reply.StatusCode);
        Assert.Equal("text/plain; charset=utf-8", reply.ContentType);
        Assert.Equal($"{phrase}: why", Encoding.UTF8.GetString(reply.Body));
    }

    [Fact]
    public void HasEachErrorReason()
    {
        Assert.Equal(14, Enum.GetValues<ServiceErrorReason>().Length);

        // a reason that isn't a case is an internal server error
        ServiceErrorReason other = (ServiceErrorReason)14;
        Assert.Equal("500 Internal Server Error", other.Text);

        // a status that isn't a reason
        Assert.Null(ServiceErrorReason.FromStatusCode(418));
    }

    [Theory]
    [InlineData("type", 2u)]
    [InlineData("self", 3u)]
    [InlineData("handle", 4u)]
    [InlineData("new", 5u)]
    public async Task HandlesCallsNamedLikeKeywords(string call, uint response)
    {
        NamesService<NoContext> service = new NamesService<NoContext>(new TestNames());
        byte[] one = [1, 0, 0, 0];
        byte[] found = await Handle(service, call, one);
        Assert.Equal(response, BinaryPrimitives.ReadUInt32LittleEndian(found));
    }

    [Theory]
    [MemberData(nameof(Vectors))]
    public async Task HandlesVectors(
        string service, string call, string format, string request, string? response, int status)
    {
        Format callFormat = Format.FromName(format) ?? throw new ArgumentException(format);
        IService<NoContext> dispatcher = service switch
        {
            "services.Greeter" => new GreeterService<NoContext>(new TestGreeter()),
            "services.Names" => new NamesService<NoContext>(new TestNames()),
            "services.Silent" => new SilentService<NoContext>(new TestSilent()),
            _ => throw new ArgumentException(service),
        };
        Task<byte[]> found = dispatcher.HandleAsync(
            default, call, callFormat, Bytes(callFormat, request), CancellationToken.None);
        if (response is null)
        {
            Assert.Equal(status, (await Fail(found)).Reason.StatusCode);
        }
        else
        {
            Assert.Equal(Bytes(callFormat, response), await found);
        }
    }

    [Fact]
    public async Task RoutesCalls()
    {
        ServiceRouter router = new ServiceRouter(new GreeterService<NoContext>(new TestGreeter()));

        byte[] point = new Point { X = 5, Y = 6 }.Encode();
        HttpReply reply = await Post(router, "/services.Greeter/step", point);
        Assert.Equal(200, reply.StatusCode);
        Assert.Equal(new Point { X = 6, Y = 7 }, Point.Decode(reply.Body));

        // an error is its status, with its reason phrase and its detail as the body
        reply = await Post(router, "/services.Greeter/step", [1]);
        Assert.Equal(400, reply.StatusCode);
        Assert.Equal("Bad Request: expected 8 bytes, got 1", Encoding.UTF8.GetString(reply.Body));
        Assert.Null(reply.Exception);

        // a path that isn't a call, and another method on the path of a call
        string[] missing = ["/services.Greeter/missing", "/services.Greeter/farewell", "/"];
        foreach (string path in missing)
        {
            Assert.Equal(404, (await Post(router, path, [])).StatusCode);
        }
        reply = await router.RouteAsync(
            "GET", "/services.Greeter/step", null, null, point, CancellationToken.None);
        Assert.Equal(405, reply.StatusCode);
        Assert.Equal("Method Not Allowed", Encoding.UTF8.GetString(reply.Body));

        // an exception that isn't a service exception, without its message, for the server to log
        ServiceRouter broken = new ServiceRouter(new NamesService<NoContext>(new BrokenNames()));
        reply = await Post(broken, "/services.Names/type", [1, 0, 0, 0]);
        Assert.Equal(500, reply.StatusCode);
        Assert.Equal("Internal Server Error", Encoding.UTF8.GetString(reply.Body));
        Assert.Equal("broken", Assert.IsType<InvalidOperationException>(reply.Exception).Message);
    }

    [Fact]
    public async Task RoutesCallsOfServices()
    {
        GreeterService<NoContext> greeter = new GreeterService<NoContext>(new TestGreeter());
        NamesService<NoContext> names = new NamesService<NoContext>(new TestNames());
        ServiceRouter router = new ServiceRouter(greeter, names);
        byte[] one = [1, 0, 0, 0];
        byte[] two = [2, 0, 0, 0];
        Assert.Equal(two, (await Post(router, "/services.Names/type", one)).Body);
        Assert.Equal(200, (await Post(router, "/services.Greeter/sum", one)).StatusCode);

        // two calls with the same path
        Assert.Throws<ArgumentException>(() => new ServiceRouter(greeter, greeter));
    }

    [Fact]
    public async Task RoutesFormats()
    {
        ServiceRouter router = new ServiceRouter(new GreeterService<NoContext>(new TestGreeter()));
        byte[] point = new Point { X = 5, Y = 6 }.Encode();
        byte[] stepped = [6, 0, 0, 0, 7, 0, 0, 0];
        byte[] json = Encoding.UTF8.GetBytes("{\"x\":5,\"y\":6}");
        byte[] steppedJson = Encoding.UTF8.GetBytes("{\"x\":6,\"y\":7}");

        // the `fmt` query parameter is the format, which is binary without it
        (string Query, byte[] Request, string ContentType, byte[] Response)[] formats =
        [
            ("", point, "application/octet-stream", stepped),
            ("?fmt=binary", point, "application/octet-stream", stepped),
            ("?fmt=json", json, "application/json", steppedJson),
            ("?a=b&fmt=json", json, "application/json", steppedJson),
        ];
        foreach ((string query, byte[] request, string contentType, byte[] response) in formats)
        {
            HttpReply reply = await Post(router, $"/services.Greeter/step{query}", request);
            Assert.Equal(200, reply.StatusCode);
            Assert.Equal(contentType, reply.ContentType);
            Assert.Equal(response, reply.Body);
        }

        // the query can be without its `?`
        HttpReply bare = await router.RouteAsync(
            "POST", "/services.Greeter/step", "a=b&fmt=json", null, json, CancellationToken.None);
        Assert.Equal(steppedJson, bare.Body);

        // a format that isn't supported
        string[] unsupported = ["?fmt=yml", "?fmt="];
        foreach (string query in unsupported)
        {
            HttpReply reply = await Post(router, $"/services.Greeter/step{query}", json);
            Assert.Equal(415, reply.StatusCode);
            Assert.Equal("Unsupported Media Type", Encoding.UTF8.GetString(reply.Body));
        }

        // the content type is the format without the `fmt` parameter, which is used first
        // its parameters are ignored, even with a character that isn't ASCII
        (string Query, string ContentType, byte[] Request, int Status)[] contentTypes =
        [
            ("", "application/json", json, 200),
            ("", "application/octet-stream", point, 200),
            ("?fmt=binary", "application/json", point, 200),
            ("", "text/plain", json, 415),
            ("", "Application/JSON ; charset=utf-8", json, 200),
            ("", "application/json; title=ÿ", json, 200),
            ("", "application/jsonÿ", json, 415),
        ];
        foreach ((string query, string contentType, byte[] request, int status) in contentTypes)
        {
            string target = $"/services.Greeter/step{query}";
            Assert.Equal(status, (await Post(router, target, request, contentType)).StatusCode);
        }

        // a JSON request that isn't valid
        HttpReply invalid = await Post(router, "/services.Greeter/step?fmt=json", point);
        Assert.Equal(400, invalid.StatusCode);
    }

    [Fact]
    public async Task RoutesAuthorization()
    {
        NamesService<uint> names = new NamesService<uint>(new AddingNames());
        ServiceRouter<uint> router = new ServiceRouter<uint>(new NumberKeys(), names);
        byte[] one = [1, 0, 0, 0];

        // the context of a call is from its authorizer, which gets the call
        (string Call, string? Key, int Status, byte[] Body)[] calls =
        [
            ("type", "10", 200, [11, 0, 0, 0]),
            ("new", "100", 200, [101, 0, 0, 0]),
            ("type", null, 401, "Unauthorized"u8.ToArray()),
            ("type", "ten", 401, "Unauthorized"u8.ToArray()),
            ("new", "10", 403, "Forbidden"u8.ToArray()),
            ("missing", "10", 404, "Not Found"u8.ToArray()),
        ];
        foreach ((string call, string? key, int status, byte[] body) in calls)
        {
            HttpReply reply = await PostWithKey(router, $"/services.Names/{call}", key, one);
            Assert.Equal(status, reply.StatusCode);
            Assert.Equal(body, reply.Body);
        }

        // a call is authorized before its format is checked and its request is decoded
        string[] targets = ["/services.Names/type", "/services.Names/type?fmt=yml"];
        foreach (string target in targets)
        {
            Assert.Equal(401, (await PostWithKey(router, target, null, [1])).StatusCode);
        }
        HttpReply invalid = await PostWithKey(router, "/services.Names/type", "10", [1]);
        Assert.Equal(400, invalid.StatusCode);
    }

    [Fact]
    public async Task CallsClients()
    {
        LocalTransport transport = new LocalTransport(new GreeterService<NoContext>(new TestGreeter()));
        GreeterClient client = new GreeterClient(transport);
        CancellationToken none = CancellationToken.None;

        GreetResponse response = await client.GreetAsync(new GreetRequest { Name = "Ada" }, none);
        Assert.Equal("Hello, Ada!", response.Greeting);
        Point point = new Point { X = 1, Y = 2 };
        Assert.Equal(new Point { X = 2, Y = 3 }, await client.StepAsync(point, none));
        Assert.Equal(Color.Green, await client.ColorAsync(2, none));
        Assert.Null(await client.ColorAsync(0, none));
        Assert.Equal(6UL, await client.SumAsync([1, 2, 3], none));

        // an error of the call
        ServiceErrorReason reason = await ClientReason(client.GreetAsync(new GreetRequest(), none));
        Assert.Equal(ServiceErrorReason.BadRequest, reason);

        // the methods of a client are named like those of the interface
        NamesService<NoContext> service = new NamesService<NoContext>(new TestNames());
        NamesClient names = new NamesClient(new LocalTransport(service));
        Assert.Equal(2U, await names.TypeAsync(1, none));
        Assert.Equal(3U, await names.SelfAsync(1, none));
        Assert.Equal(4U, await names.HandleAsync(1, none));
        Assert.Equal(5U, await names.NewAsync(1, none));
    }

    [Fact]
    public async Task CallsClientsOfSubServices()
    {
        CancellationToken none = CancellationToken.None;
        LocalTransport items = new LocalTransport(new ItemsService<NoContext>(new TestItems()));
        ShopClient shop = new ShopClient(items);
        Assert.Same(items, shop.Carts.Items.Transport);
        Assert.Equal(300UL, await shop.Items.PriceAsync(3, none));
        Assert.Equal(400UL, await shop.Carts.Items.PriceAsync(4, none));
        ServiceErrorReason reason = await ClientReason(shop.Carts.CountAsync(5, none));
        Assert.Equal(ServiceErrorReason.NotFound, reason);

        // a service with calls and a sub-service
        shop = new ShopClient(new LocalTransport(new CartsService<NoContext>(new TestCarts())));
        Assert.Equal(6U, await shop.Carts.CountAsync(5, none));

        // a sub-service of another schema file
        shop = new ShopClient(new LocalTransport(new GreeterService<NoContext>(new TestGreeter())));
        Assert.Equal(6UL, await shop.Greeter.SumAsync([1, 2, 3], none));

        // sub-services named like the members of a client and like keywords
        SubNamesClient names = new SubNamesClient(items);
        Assert.Equal(100UL, await names.Transport_.PriceAsync(1, none));
        Assert.Equal(200UL, await names.New.PriceAsync(2, none));
        Assert.Equal(300UL, await names.Type.PriceAsync(3, none));
        Assert.Equal(400UL, await names.Self.PriceAsync(4, none));
        Assert.Equal(500UL, await names.Property.PriceAsync(5, none));
        Assert.Equal(600UL, await names.Goods.PriceAsync(6, none));
    }

    [Fact]
    public async Task CallsJsonClients()
    {
        GreeterService<NoContext> service = new GreeterService<NoContext>(new TestGreeter());
        LocalTransport<NoContext> transport = new LocalTransport(service).WithFormat(Format.Json);
        Assert.Equal(Format.Json, transport.Format);
        GreeterClient client = new GreeterClient(transport);
        CancellationToken none = CancellationToken.None;

        // a call is in the format of the transport
        GreetResponse response = await client.GreetAsync(new GreetRequest { Name = "Ada" }, none);
        Assert.Equal("Hello, Ada!", response.Greeting);
        Point point = new Point { X = 1, Y = 2 };
        Assert.Equal(new Point { X = 2, Y = 3 }, await client.StepAsync(point, none));
        Assert.Equal(Color.Green, await client.ColorAsync(2, none));
        Assert.Equal(6UL, await client.SumAsync([1, 2, 3], none));
        ServiceErrorReason reason = await ClientReason(client.GreetAsync(new GreetRequest(), none));
        Assert.Equal(ServiceErrorReason.BadRequest, reason);

        // a response that isn't JSON of the type
        client = new GreeterClient(new FixedTransport(Format.Json, "{\"x\":1}"u8.ToArray()));
        ClientException error =
            await Assert.ThrowsAsync<ClientException>(() => client.StepAsync(point, none));
        Assert.Equal(ClientErrorKind.InvalidResponse, error.Kind);
        Assert.IsType<PacketException>(error.InnerException);

        // a format that isn't a case
        client = new GreeterClient(new FixedTransport((Format)2, []));
        error = await Assert.ThrowsAsync<ClientException>(() => client.StepAsync(point, none));
        Assert.Equal(ClientErrorKind.InvalidRequest, error.Kind);
    }

    [Fact]
    public async Task FailsClientCalls()
    {
        // a local transport gives every call the same context
        NamesService<uint> service = new NamesService<uint>(new AddingNames());
        LocalTransport<uint> transport = new LocalTransport<uint>(service, 10);
        CancellationToken none = CancellationToken.None;
        Assert.Equal(11U, await new NamesClient(transport).TypeAsync(1, none));

        // a local transport only has its own service
        byte[] one = [1, 0, 0, 0];
        Task<byte[]> found = transport.CallAsync("services.Greeter", "type", one, none);
        Assert.Equal(ServiceErrorReason.NotFound, await ClientReason(found));
        found = transport.CallAsync("services.Names", "missing", one, none);
        Assert.Equal(ServiceErrorReason.NotFound, await ClientReason(found));

        // a response that isn't a value of the type
        GreeterClient client = new GreeterClient(new FixedTransport(Format.Binary, [1, 2, 3]));
        Point point = new Point { X = 1, Y = 2 };
        ClientException error =
            await Assert.ThrowsAsync<ClientException>(() => client.StepAsync(point, none));
        Assert.Equal(ClientErrorKind.InvalidResponse, error.Kind);
        Assert.Null(error.ServiceError);
        Assert.IsType<PacketException>(error.InnerException);
    }

    [Fact]
    public async Task CallsHttpClients()
    {
        NamesService<uint> service = new NamesService<uint>(new AddingNames());
        ServiceRouter<uint> names = new ServiceRouter<uint>(new NumberKeys(), service);
        ServiceRouter greeter = new ServiceRouter(new GreeterService<NoContext>(new TestGreeter()));
        using HttpClient http = new HttpClient(new RouterHandler(names, greeter));
        CancellationToken none = CancellationToken.None;

        // a call goes to the router, and its headers go with it
        HttpTransport transport = new HttpTransport(http, new Uri("http://localhost/api/"));
        GreeterClient client = new GreeterClient(transport);
        Point point = new Point { X = 1, Y = 2 };
        Assert.Equal(new Point { X = 2, Y = 3 }, await client.StepAsync(point, none));
        Assert.Equal(6UL, await client.SumAsync([1, 2, 3], none));
        NamesClient keyed = new NamesClient(transport.WithHeader("Authorization", "10"));
        Assert.Equal(11U, await keyed.TypeAsync(1, none));

        // an error is the reason of its status, with its detail from the body
        Assert.Equal(ServiceErrorReason.Forbidden, await ClientReason(keyed.NewAsync(1, none)));
        Task<uint> unkeyed = new NamesClient(transport).TypeAsync(1, none);
        Assert.Equal(ServiceErrorReason.Unauthorized, await ClientReason(unkeyed));
        byte[] truncated = [1];
        ClientException error = await Assert.ThrowsAsync<ClientException>(
            () => transport.CallAsync("services.Greeter", "step", truncated, none));
        ServiceException? serviceError = error.ServiceError;
        Assert.NotNull(serviceError);
        Assert.Equal(ServiceErrorReason.BadRequest, serviceError.Reason);
        Assert.Equal("expected 8 bytes, got 1", serviceError.Detail);
        Task<byte[]> found = transport.CallAsync("services.Greeter", "missing", truncated, none);
        Assert.Equal(ServiceErrorReason.NotFound, await ClientReason(found));

        // a call in JSON, and its error
        HttpTransport json = transport.WithFormat(Format.Json);
        GreeterClient jsonClient = new GreeterClient(json);
        Assert.Equal(new Point { X = 2, Y = 3 }, await jsonClient.StepAsync(point, none));
        Assert.Equal(6UL, await jsonClient.SumAsync([1, 2, 3], none));
        Task<GreetResponse> nameless = jsonClient.GreetAsync(new GreetRequest(), none);
        Assert.Equal(ServiceErrorReason.BadRequest, await ClientReason(nameless));
        found = json.CallAsync("services.Greeter", "step", truncated, none);
        Assert.Equal(ServiceErrorReason.BadRequest, await ClientReason(found));

        // a status that isn't a reason
        error = await Assert.ThrowsAsync<ClientException>(
            () => transport.CallAsync("services.Greeter", "teapot", truncated, none));
        Assert.Equal(ClientErrorKind.Transport, error.Kind);

        // a header of the content isn't a header of a request
        Assert.Throws<ArgumentException>(() => transport.WithHeader("Content-Type", "text/plain"));
    }

    /// <summary>
    /// Handles the <paramref name="call"/> with the binary <paramref name="request"/>.
    /// </summary>
    private static Task<byte[]> Handle(IService<NoContext> service, string call, byte[] request)
    {
        return service.HandleAsync(default, call, Format.Binary, request, CancellationToken.None);
    }

    /// <summary>
    /// Gets the service exception that the <paramref name="task"/> fails with.
    /// </summary>
    private static Task<ServiceException> Fail(Task<byte[]> task)
    {
        return Assert.ThrowsAsync<ServiceException>(() => task);
    }

    /// <summary>
    /// Gets the reason of the service error that the <paramref name="task"/> of a client fails with.
    /// </summary>
    private static async Task<ServiceErrorReason> ClientReason<T>(Task<T> task)
    {
        ClientException error = await Assert.ThrowsAsync<ClientException>(() => task);
        Assert.Equal(ClientErrorKind.Service, error.Kind);
        ServiceException? serviceError = error.ServiceError;
        Assert.NotNull(serviceError);
        return serviceError.Reason;
    }

    /// <summary>
    /// Posts the <paramref name="request"/> to the <paramref name="target"/>: a path and a query.
    /// </summary>
    private static Task<HttpReply> Post(
        ServiceRouter router, string target, byte[] request, string? contentType = null)
    {
        int start = target.IndexOf('?', StringComparison.Ordinal);
        string path = start < 0 ? target : target[..start];
        string? query = start < 0 ? null : target[start..];
        return router.RouteAsync("POST", path, query, contentType, request, CancellationToken.None);
    }

    /// <summary>
    /// Posts the <paramref name="request"/> with the <paramref name="key"/> to a target.
    /// </summary>
    /// <remarks>
    /// The key is in the <c>authorization</c> header, whose name is in lower case like in HTTP/2.
    /// </remarks>
    private static Task<HttpReply> PostWithKey<TContext>(
        ServiceRouter<TContext> router, string target, string? key, byte[] request)
    {
        int start = target.IndexOf('?', StringComparison.Ordinal);
        string path = start < 0 ? target : target[..start];
        string? query = start < 0 ? null : target[start..];
        Dictionary<string, string> headers = new Dictionary<string, string>();
        if (key is not null)
        {
            headers.Add("authorization", key);
        }
        HttpRequestHead head = new HttpRequestHead("POST", path, query, headers);
        return router.RouteAsync(head, request, CancellationToken.None);
    }

    /// <summary>
    /// Gets the bytes of the <paramref name="text"/> of a vector in the <paramref name="format"/>.
    /// </summary>
    private static byte[] Bytes(Format format, string text)
    {
        return format == Format.Binary ? Convert.FromHexString(text) : Encoding.UTF8.GetBytes(text);
    }

    /// <summary>
    /// The greeter of the tests.
    /// </summary>
    internal sealed class TestGreeter : IGreeter<NoContext>
    {
        public Task<GreetResponse> GreetAsync(
            NoContext context, GreetRequest request, CancellationToken cancellationToken)
        {
            string name = request.Name ?? throw new ServiceException(ServiceErrorReason.BadRequest);
            return Task.FromResult(new GreetResponse { Greeting = $"Hello, {name}!" });
        }

        public Task<Point> StepAsync(
            NoContext context, Point request, CancellationToken cancellationToken)
        {
            return Task.FromResult(new Point { X = request.X + 1, Y = request.Y + 1 });
        }

        public Task<Color?> ColorAsync(
            NoContext context, ushort request, CancellationToken cancellationToken)
        {
            return Task.FromResult(request == 0 ? null : (Color?)request);
        }

        public Task<ulong> SumAsync(
            NoContext context, List<uint> request, CancellationToken cancellationToken)
        {
            ulong sum = 0;
            foreach (uint number in request)
            {
                sum += number;
            }
            return Task.FromResult(sum);
        }
    }

    /// <summary>
    /// The service with calls named like keywords and like the members of its dispatcher.
    /// </summary>
    private sealed class TestNames : INames<NoContext>
    {
        public Task<uint> TypeAsync(
            NoContext context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromResult(request + 1);
        }

        public Task<uint> SelfAsync(
            NoContext context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromResult(request + 2);
        }

        public Task<uint> HandleAsync(
            NoContext context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromResult(request + 3);
        }

        public Task<uint> NewAsync(
            NoContext context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromResult(request + 4);
        }
    }

    /// <summary>
    /// The items of the tests, whose prices are 100 times their numbers.
    /// </summary>
    private sealed class TestItems : IItems<NoContext>
    {
        public Task<ulong> PriceAsync(
            NoContext context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromResult(request * 100UL);
        }
    }

    /// <summary>
    /// The carts of the tests, which have one more item than their numbers.
    /// </summary>
    private sealed class TestCarts : ICarts<NoContext>
    {
        public Task<uint> CountAsync(
            NoContext context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromResult(request + 1);
        }
    }

    /// <summary>
    /// The service without calls of the tests.
    /// </summary>
    private sealed class TestSilent : ISilent<NoContext>;

    /// <summary>
    /// A service whose calls fail with an exception that isn't a service exception.
    /// </summary>
    internal sealed class BrokenNames : INames<NoContext>
    {
        public Task<uint> TypeAsync(
            NoContext context, uint request, CancellationToken cancellationToken)
        {
            throw new InvalidOperationException("broken");
        }

        public Task<uint> SelfAsync(
            NoContext context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromException<uint>(new InvalidOperationException("broken"));
        }

        public Task<uint> HandleAsync(
            NoContext context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromException<uint>(new InvalidOperationException("broken"));
        }

        public Task<uint> NewAsync(
            NoContext context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromException<uint>(new InvalidOperationException("broken"));
        }
    }

    /// <summary>
    /// A runtime service with a call that fails with the <paramref name="error"/>.
    /// </summary>
    private sealed class FailingService(ServiceException error) : IService<NoContext>
    {
        public string Name => "tests.Failing";

        public IReadOnlyList<string> Calls => ["fail"];

        public Task<byte[]> HandleAsync(
            NoContext context,
            string call,
            Format format,
            ReadOnlyMemory<byte> request,
            CancellationToken cancellationToken)
        {
            return Task.FromException<byte[]>(error);
        }
    }

    /// <summary>
    /// The service of the tests with a context, which is the number its calls add to a request.
    /// </summary>
    internal sealed class AddingNames : INames<uint>
    {
        public Task<uint> TypeAsync(uint context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromResult(request + context);
        }

        public Task<uint> SelfAsync(uint context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromResult(request + context);
        }

        public Task<uint> HandleAsync(uint context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromResult(request + context);
        }

        public Task<uint> NewAsync(uint context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromResult(request + context);
        }
    }

    /// <summary>
    /// The authorizer of the tests, whose key is the number that is the context.
    /// </summary>
    /// <remarks>
    /// The <c>new</c> call needs a key of at least 100.
    /// </remarks>
    internal sealed class NumberKeys : IAuthorizer<uint>
    {
        public Task<uint> AuthorizeAsync(
            string service,
            string call,
            HttpRequestHead request,
            CancellationToken cancellationToken)
        {
            Assert.Equal("services.Names", service);
            if (!request.Headers.TryGetValue("Authorization", out string? text)
                || !uint.TryParse(text, NumberStyles.None, CultureInfo.InvariantCulture, out uint key))
            {
                throw new ServiceException(ServiceErrorReason.Unauthorized);
            }
            if (call == "new" && key < 100)
            {
                throw new ServiceException(ServiceErrorReason.Forbidden);
            }
            return Task.FromResult(key);
        }
    }

    /// <summary>
    /// The transport of the tests that answers every call with the same <paramref name="response"/>.
    /// </summary>
    /// <remarks>
    /// The response is in the <paramref name="format"/>.
    /// </remarks>
    private sealed class FixedTransport(Format format, byte[] response) : ITransport
    {
        public Format Format => format;

        public Task<byte[]> CallAsync(
            string service,
            string call,
            ReadOnlyMemory<byte> request,
            CancellationToken cancellationToken)
        {
            return Task.FromResult(response);
        }
    }

    /// <summary>
    /// The HTTP handler of the tests, which routes a request under <c>/api</c> in this process.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>A call of <c>services.Names</c> goes to the <paramref name="names"/> router.</item>
    /// <item>Any other call goes to the <paramref name="greeter"/> router.</item>
    /// <item>The <c>teapot</c> call of <c>services.Greeter</c> is answered with <c>418</c>.</item>
    /// </list>
    /// </remarks>
    private sealed class RouterHandler(ServiceRouter<uint> names, ServiceRouter greeter)
        : HttpMessageHandler
    {
        protected override async Task<HttpResponseMessage> SendAsync(
            HttpRequestMessage request, CancellationToken cancellationToken)
        {
            Uri uri = request.RequestUri ?? throw new ArgumentException("no URI", nameof(request));
            Assert.StartsWith("/api/", uri.AbsolutePath, StringComparison.Ordinal);
            string path = uri.AbsolutePath["/api".Length..];
            if (path == "/services.Greeter/teapot")
            {
                return new HttpResponseMessage((HttpStatusCode)418);
            }
            Dictionary<string, string> headers = new Dictionary<string, string>();
            foreach ((string name, IEnumerable<string> values) in request.Headers)
            {
                headers.Add(name, string.Join(", ", values));
            }
            byte[] body = [];
            if (request.Content is not null)
            {
                foreach ((string name, IEnumerable<string> values) in request.Content.Headers)
                {
                    headers.Add(name, string.Join(", ", values));
                }
                body = await request.Content.ReadAsByteArrayAsync(cancellationToken);
            }
            HttpRequestHead head = new HttpRequestHead(
                request.Method.Method, path, uri.Query, headers);
            HttpReply reply = path.StartsWith("/services.Names/", StringComparison.Ordinal)
                ? await names.RouteAsync(head, body, cancellationToken)
                : await greeter.RouteAsync(head, body, cancellationToken);
            HttpResponseMessage response = new HttpResponseMessage((HttpStatusCode)reply.StatusCode)
            {
                Content = new ByteArrayContent(reply.Body),
            };
            response.Content.Headers.ContentType = MediaTypeHeaderValue.Parse(reply.ContentType);
            return response;
        }
    }
}
