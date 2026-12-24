using System;
using System.Collections.Generic;
using System.Linq;
using System.Net;
using System.Net.Http;
using System.Text;
using System.Text.Unicode;
using System.Threading;
using System.Threading.Tasks;
using ProtoPacket.Codecs;
using ProtoPacket.Services;
using ProtoPacket.Test.Enums.Colors;
using ProtoPacket.Test.Services;
using ProtoPacket.Test.Structs.Nested;
using Xunit;

namespace ProtoPacket.Fuzz;

/// <summary>
/// The <c>services</c> target: any bytes as the request of each call of each service, and as the response its client gets.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A request that isn't valid is a bad request.</item>
/// <item>A binary request and the JSON of the request get the same response, or fail the same.</item>
/// <item>A response reads the same through a client, or is an invalid response.</item>
/// <item>The line of a service is before the name of a call, which isn't found when the service doesn't have it.</item>
/// </list>
/// </remarks>
internal static class ServicesTarget
{
    /// <summary>
    /// The HTTP statuses that aren't a success, each with the kind of its error.
    /// </summary>
    private static readonly (HttpStatusCode Status, ClientErrorKind Kind)[] Failures =
    [
        (HttpStatusCode.BadRequest, ClientErrorKind.Service),
        (HttpStatusCode.Redirect, ClientErrorKind.Transport),
    ];

    /// <summary>
    /// Gets the check of each call by its path, and the check of the names of each service by its name.
    /// </summary>
    public static Dictionary<string, Action<byte[]>> Checks()
    {
        CancellationToken none = CancellationToken.None;
        Dictionary<string, Action<byte[]>> checks = new Dictionary<string, Action<byte[]>>
        {
            ["services.Greeter/greet"] =
                CallCheck<GreetRequest, GreetRequestCodec, GreetResponse, GreetResponseCodec>(
                    FuzzServices.Greeter,
                    "greet",
                    transport => new GreeterClient(transport).GreetAsync(new GreetRequest(), none)),
            ["services.Greeter/step"] = CallCheck<Point, PointCodec, Point, PointCodec>(
                FuzzServices.Greeter,
                "step",
                transport => new GreeterClient(transport).StepAsync(new Point { X = 1, Y = 2 }, none)),
            ["services.Greeter/color"] =
                CallCheck<ushort, U16Codec, Color?, ValueNullableCodec<Color, ColorCodec>>(
                    FuzzServices.Greeter,
                    "color",
                    transport => new GreeterClient(transport).ColorAsync(1, none)),
            ["services.Greeter/sum"] = CallCheck<List<uint>, ListCodec<uint, U32Codec>, ulong, U64Codec>(
                FuzzServices.Greeter,
                "sum",
                transport => new GreeterClient(transport).SumAsync([1], none)),
            ["services.Names/type"] = NamesCheck("type", client => client.TypeAsync(1, none)),
            ["services.Names/self"] = NamesCheck("self", client => client.SelfAsync(1, none)),
            ["services.Names/handle"] = NamesCheck("handle", client => client.HandleAsync(1, none)),
            ["services.Names/new"] = NamesCheck("new", client => client.NewAsync(1, none)),
        };
        foreach (IService<NoContext> service in FuzzServices.All)
        {
            Assert.All(service.Calls, call => Assert.Contains($"{service.Name}/{call}", checks.Keys));
            checks[service.Name] = bytes => CheckName(service, bytes);
        }
        return checks;
    }

    /// <summary>
    /// Gets the check of a call of <c>services.Names</c>, which are all of a number.
    /// </summary>
    private static Action<byte[]> NamesCheck(string call, Func<NamesClient, Task<uint>> send)
    {
        return CallCheck<uint, U32Codec, uint, U32Codec>(
            FuzzServices.Names, call, transport => send(new NamesClient(transport)));
    }

    /// <summary>
    /// Gets the check of a call, which its client makes with <paramref name="send"/>.
    /// </summary>
    private static Action<byte[]> CallCheck<TRequest, TRequestCodec, TResponse, TResponseCodec>(
        IService<NoContext> service, string call, Func<ITransport, Task<TResponse>> send)
        where TRequestCodec : ICodec<TRequest>
        where TResponseCodec : ICodec<TResponse>
    {
        return bytes =>
        {
            CheckRequest<TRequest, TRequestCodec, TResponse, TResponseCodec>(service, call, bytes);
            CheckResponse<TResponse, TResponseCodec>(send, bytes);
        };
    }

    /// <summary>
    /// Checks the <paramref name="bytes"/> as the request of the <paramref name="call"/>, in binary and in JSON.
    /// </summary>
    private static void CheckRequest<TRequest, TRequestCodec, TResponse, TResponseCodec>(
        IService<NoContext> service, string call, byte[] bytes)
        where TRequestCodec : ICodec<TRequest>
        where TResponseCodec : ICodec<TResponse>
    {
        (_, ServiceException? jsonError) = FuzzServices.Handle(service, call, Format.Json, bytes);
        Assert.Equal(ServiceErrorReason.BadRequest, jsonError?.Reason ?? ServiceErrorReason.BadRequest);

        (byte[]? binary, ServiceException? error) = FuzzServices.Handle(service, call, Format.Binary, bytes);
        if (!TryDecode<TRequest, TRequestCodec>(Format.Binary, bytes, out TRequest request))
        {
            Assert.Equal(ServiceErrorReason.BadRequest, error?.Reason);
            return;
        }
        byte[] text = Encoding.UTF8.GetBytes(Packet.ToJson<TRequest, TRequestCodec>(request));
        (byte[]? json, jsonError) = FuzzServices.Handle(service, call, Format.Json, text);
        Assert.Equal(error?.Reason, jsonError?.Reason);
        if (binary is not null && json is not null)
        {
            TResponse response = Packet.Decode<TResponse, TResponseCodec>(binary);
            Assert.Equal(Packet.ToJson<TResponse, TResponseCodec>(response), Encoding.UTF8.GetString(json));
        }
    }

    /// <summary>
    /// Checks the <paramref name="bytes"/> as the response of a client, in process and over HTTP.
    /// </summary>
    private static void CheckResponse<TResponse, TResponseCodec>(
        Func<ITransport, Task<TResponse>> send, byte[] bytes)
        where TResponseCodec : ICodec<TResponse>
    {
        foreach (Format format in new[] { Format.Binary, Format.Json })
        {
            bool isValid = TryDecode<TResponse, TResponseCodec>(format, bytes, out TResponse expected);
            using HttpClient client = new HttpClient(new FixedHandler(HttpStatusCode.OK, bytes));
            foreach (ITransport transport in new ITransport[] { new FixedTransport(format, bytes), Http(client, format) })
            {
                (TResponse? response, ClientException? error) = Send(send, transport);
                Assert.Equal(isValid ? null : ClientErrorKind.InvalidResponse, error?.Kind);
                Assert.True(!isValid || TResponseCodec.AreEqual(expected, response!));
            }
        }
        foreach ((HttpStatusCode status, ClientErrorKind kind) in Failures)
        {
            using HttpClient client = new HttpClient(new FixedHandler(status, bytes));
            (_, ClientException? error) = Send(send, Http(client, Format.Binary));
            Assert.Equal(kind, error?.Kind);
            Assert.Equal(ServiceErrorReason.FromStatusCode((int)status), error?.ServiceError?.Reason);
        }
    }

    /// <summary>
    /// Checks the <paramref name="bytes"/> as the name of a call of the <paramref name="service"/>, and as the name of a format.
    /// </summary>
    private static void CheckName(IService<NoContext> service, byte[] bytes)
    {
        if (!Utf8.IsValid(bytes))
        {
            return;
        }
        string name = Encoding.UTF8.GetString(bytes);
        _ = Format.FromName(name) ?? Format.FromMediaType(name);
        if (service.Calls.Contains(name))
        {
            return;
        }
        foreach (Format format in new[] { Format.Binary, Format.Json })
        {
            (_, ServiceException? error) = FuzzServices.Handle(service, name, format, bytes);
            Assert.Equal(ServiceErrorReason.NotFound, error?.Reason);
        }
    }

    /// <summary>
    /// Decodes the <paramref name="bytes"/> in the <paramref name="format"/>.
    /// </summary>
    /// <returns>Whether they are a value.</returns>
    private static bool TryDecode<T, TCodec>(Format format, byte[] bytes, out T value)
        where TCodec : ICodec<T>
    {
        try
        {
            value = format == Format.Json ? Packet.FromJson<T, TCodec>(bytes) : Packet.Decode<T, TCodec>(bytes);
            return true;
        }
        catch (PacketException)
        {
            value = default!;
            return false;
        }
    }

    /// <summary>
    /// Makes a call through the <paramref name="transport"/>.
    /// </summary>
    /// <returns>The response or the error of the client. Any other exception is thrown.</returns>
    private static (TResponse? Response, ClientException? Error) Send<TResponse>(
        Func<ITransport, Task<TResponse>> send, ITransport transport)
    {
        try
        {
            return (send(transport).GetAwaiter().GetResult(), null);
        }
        catch (ClientException exception)
        {
            return (default, exception);
        }
    }

    /// <summary>
    /// Gets the HTTP transport of the <paramref name="client"/> in the <paramref name="format"/>.
    /// </summary>
    private static HttpTransport Http(HttpClient client, Format format)
    {
        return new HttpTransport(client, new Uri("http://localhost")).WithFormat(format);
    }

    /// <summary>
    /// A transport that answers every call with the <paramref name="response"/>.
    /// </summary>
    private sealed class FixedTransport(Format format, byte[] response) : ITransport
    {
        public Format Format => format;

        public Task<byte[]> CallAsync(
            string service, string call, ReadOnlyMemory<byte> request, CancellationToken cancellationToken)
        {
            return Task.FromResult(response);
        }
    }

    /// <summary>
    /// An HTTP handler that answers every request with the <paramref name="status"/> and the <paramref name="body"/>.
    /// </summary>
    private sealed class FixedHandler(HttpStatusCode status, byte[] body) : HttpMessageHandler
    {
        protected override Task<HttpResponseMessage> SendAsync(
            HttpRequestMessage request, CancellationToken cancellationToken)
        {
            return Task.FromResult(new HttpResponseMessage(status) { Content = new ByteArrayContent(body) });
        }
    }
}
