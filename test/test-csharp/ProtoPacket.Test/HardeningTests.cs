using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.Http;
using System.Net.Http.Headers;
using System.Numerics;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Hosting;
using Microsoft.Extensions.Logging;
using ProtoPacket.AspNetCore;
using ProtoPacket.Codecs;
using ProtoPacket.Services;
using ProtoPacket.Test.Services;
using ProtoPacket.Test.Structs.Fields;
using ProtoPacket.Test.Structs.Nested;
using Xunit;
using Price = ProtoPacket.Fixed64<ProtoPacket.Codecs.Digits<ProtoPacket.Codecs.Digit1, ProtoPacket.Codecs.Digit0>, ProtoPacket.Codecs.Digit2>;
using PriceCodec = ProtoPacket.Codecs.Fixed64Codec<ProtoPacket.Codecs.Digits<ProtoPacket.Codecs.Digit1, ProtoPacket.Codecs.Digit0>, ProtoPacket.Codecs.Digit2>;
using static ProtoPacket.Test.Tests.ServiceTests;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests security, DoS, HTTP, JSON and codec hardening for the C# runtime.
/// </summary>
public class HardeningTests
{
    [Fact]
    public async Task HardensHttpTransport()
    {
        using HttpClient raw = new HttpClient(new StubHandler((request, _) =>
        {
            Uri uri = request.RequestUri!;
            if (uri.AbsolutePath.EndsWith("/echo", StringComparison.Ordinal))
            {
                string auth = request.Headers.TryGetValues("Authorization", out IEnumerable<string>? values)
                    ? string.Join("|", values)
                    : "";
                string payload = $"{uri.AbsolutePath}|{uri.Query}|{auth}";
                return Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK)
                {
                    Content = new ByteArrayContent(Encoding.UTF8.GetBytes(payload)),
                });
            }
            if (uri.AbsolutePath.EndsWith("/big", StringComparison.Ordinal))
            {
                return Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK)
                {
                    Content = new ByteArrayContent(new byte[64]),
                });
            }
            if (uri.AbsolutePath.EndsWith("/proxy502", StringComparison.Ordinal))
            {
                return Task.FromResult(new HttpResponseMessage(HttpStatusCode.BadGateway)
                {
                    Content = new ByteArrayContent(Encoding.UTF8.GetBytes("upstream gateway failed")),
                });
            }
            if (uri.AbsolutePath.EndsWith("/badutf8", StringComparison.Ordinal))
            {
                return Task.FromResult(new HttpResponseMessage(HttpStatusCode.BadGateway)
                {
                    Content = new ByteArrayContent([0xFF, 0xFE]),
                });
            }
            return Task.FromResult(new HttpResponseMessage(HttpStatusCode.NotFound));
        }));

        // Rejects non-HTTP and relative URLs.
        Assert.Throws<ArgumentException>(() => new HttpTransport(raw, new Uri("/relative", UriKind.Relative)));
        Assert.Throws<ArgumentException>(() => new HttpTransport(raw, new Uri("file:///etc/passwd")));
        Assert.Throws<ArgumentOutOfRangeException>(() => new HttpTransport(raw, new Uri("http://localhost")).WithMaxResponseBytes(-1));
        Assert.Throws<ArgumentOutOfRangeException>(() => new HttpTransport(raw, new Uri("http://localhost")).WithFormat((Format)99));

        // Validates header names and values and replaces case-insensitively.
        HttpTransport transport = new HttpTransport(raw, new Uri("http://localhost/api/?v=1#frag"));
        Assert.Throws<ArgumentException>(() => transport.WithHeader("Bad Name", "ok"));
        Assert.Throws<ArgumentException>(() => transport.WithHeader("X-Test", "bad\r\nvalue"));
        Assert.Throws<ArgumentException>(() => transport.WithHeader("X-Test", "bad\0value"));
        HttpTransport replaced = transport
            .WithHeader("Authorization", "first")
            .WithHeader("authorization", "second");
        byte[] echoed = await replaced.CallAsync("services.Greeter", "echo", ReadOnlyMemory<byte>.Empty, CancellationToken.None);
        Assert.Equal("/api/services.Greeter/echo|?v=1|second", Encoding.UTF8.GetString(echoed));

        // Rejects unsafe service or call segments.
        foreach (string bad in new[] { "", ".", "..", "a/b", "a\\b", "a?b", "a#b", "a%2Fb", "a\nb" })
        {
            ClientException serviceErr = await Assert.ThrowsAsync<ClientException>(
                () => transport.CallAsync(bad, "echo", ReadOnlyMemory<byte>.Empty, CancellationToken.None));
            Assert.Equal(ClientErrorKind.Transport, serviceErr.Kind);
            ClientException callErr = await Assert.ThrowsAsync<ClientException>(
                () => transport.CallAsync("services.Greeter", bad, ReadOnlyMemory<byte>.Empty, CancellationToken.None));
            Assert.Equal(ClientErrorKind.Transport, callErr.Kind);
        }

        // Enforces response size limit.
        HttpTransport capped = transport.WithMaxResponseBytes(32);
        ClientException tooBig = await Assert.ThrowsAsync<ClientException>(
            () => capped.CallAsync("services.Greeter", "big", ReadOnlyMemory<byte>.Empty, CancellationToken.None));
        Assert.Equal(ClientErrorKind.Transport, tooBig.Kind);

        // Preserves proxy 502 UTF-8 detail and drops invalid UTF-8 detail.
        ClientException proxyErr = await Assert.ThrowsAsync<ClientException>(
            () => capped.CallAsync("services.Greeter", "proxy502", ReadOnlyMemory<byte>.Empty, CancellationToken.None));
        Assert.Equal(ClientErrorKind.Service, proxyErr.Kind);
        Assert.Equal(ServiceErrorReason.BadGateway, proxyErr.ServiceError!.Reason);
        Assert.Equal("upstream gateway failed", proxyErr.ServiceError.Detail);

        ClientException badUtf8 = await Assert.ThrowsAsync<ClientException>(
            () => capped.CallAsync("services.Greeter", "badutf8", ReadOnlyMemory<byte>.Empty, CancellationToken.None));
        Assert.Equal(ClientErrorKind.Service, badUtf8.Kind);
        Assert.Equal(ServiceErrorReason.BadGateway, badUtf8.ServiceError!.Reason);
        Assert.Null(badUtf8.ServiceError.Detail);
    }

    [Fact]
    public async Task HardensRouterAndAspNetCore()
    {
        // Case-variant duplicate headers merge without throwing.
        Dictionary<string, string> headers = new Dictionary<string, string>(StringComparer.Ordinal)
        {
            ["X-Tag"] = "one",
            ["x-tag"] = "two",
        };
        HttpRequestHead merged = new HttpRequestHead("POST", "/services.Greeter/step", null, headers);
        Assert.Equal("one, two", merged.Headers["X-Tag"]);

        // 405 reply includes Allow: POST and does not read body stream.
        ServiceRouter router = new ServiceRouter(new GreeterService<NoContext>(new TestGreeter()));
        TrackingStream unread = new TrackingStream(new byte[1024]);
        HttpReply methodErr = await router.RouteAsync(
            new HttpRequestHead("GET", "/services.Greeter/step", null, new Dictionary<string, string>()),
            unread,
            1024,
            16,
            CancellationToken.None);
        Assert.Equal(405, methodErr.StatusCode);
        Assert.Equal("POST", methodErr.Allow);
        Assert.False(unread.WasRead);

        // Oversized request returns 413 Payload Too Large.
        HttpReply tooLarge = await router.RouteAsync(
            new HttpRequestHead("POST", "/services.Greeter/step", null, new Dictionary<string, string>()),
            new MemoryStream(new byte[64]),
            null,
            16,
            CancellationToken.None);
        Assert.Equal(413, tooLarge.StatusCode);
        Assert.Equal("Payload Too Large", Encoding.UTF8.GetString(tooLarge.Body));

        // EncodeResponse strips internal codec details from 500.
        ServiceException encodeErr = Assert.Throws<ServiceException>(
            () => ServiceCalls.EncodeResponse<byte[], ByteArrayCodec<Len4>>(Format.Binary, [1, 2]));
        Assert.Equal(ServiceErrorReason.InternalServerError, encodeErr.Reason);
        Assert.Null(encodeErr.Detail);

        // ASP.NET Core sends Allow: POST on 405 and 413 on oversized body.
        WebApplicationBuilder builder = WebApplication.CreateSlimBuilder();
        builder.WebHost.UseUrls("http://127.0.0.1:0");
        builder.Logging.ClearProviders();
        await using WebApplication app = builder.Build();
        app.MapProtoPacket(router, maxRequestBytes: 16);
        await app.StartAsync();

        string url = app.Urls.First();
        using HttpClient http = new HttpClient();
        using HttpResponseMessage get = await http.GetAsync($"{url}/services.Greeter/step");
        Assert.Equal(405, (int)get.StatusCode);
        Assert.Contains("POST", get.Content.Headers.Allow);

        using ByteArrayContent bigContent = new ByteArrayContent(new byte[32]);
        bigContent.Headers.ContentType = new MediaTypeHeaderValue("application/octet-stream");
        using HttpResponseMessage oversized = await http.PostAsync($"{url}/services.Greeter/step", bigContent);
        Assert.Equal(413, (int)oversized.StatusCode);
        Assert.Equal("Payload Too Large", await oversized.Content.ReadAsStringAsync());
    }

    [Fact]
    public void HardensJsonAndCodecs()
    {
        // Rejects deeply nested skipped JSON past MaxDepth.
        string deep = "{\"x\":1,\"y\":2,\"skip\":" + new string('[', 150) + new string(']', 150) + "}";
        Assert.Equal(PacketError.InvalidJson, Assert.Throws<PacketException>(() => Point.FromJson(deep)).Reason);

        // Rejects highCount > 65535 - 64 as InvalidMessage.
        byte[] badHigh = [0xC0, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0];
        Assert.Equal(
            PacketError.InvalidMessage,
            Assert.Throws<PacketException>(() => GreetRequest.Decode(badHigh)).Reason);

        // Rejects duplicate null optional fields on messages and structs.
        string[] dupMessages =
        [
            "{\"name\":null,\"name\":\"Ada\"}",
            "{\"name\":\"Ada\",\"name\":null}",
            "{\"name\":null,\"name\":null}",
            "{\"name\":null,\"1\":\"QWRh\"}",
        ];
        foreach (string json in dupMessages)
        {
            Assert.Equal(
                PacketError.InvalidJson,
                Assert.Throws<PacketException>(() => GreetRequest.FromJson(json)).Reason);
        }

        // Parses 2000 reverse-ordered unknown fields in O(N log N) and rejects duplicates.
        StringBuilder sb = new StringBuilder("{");
        for (int tag = 2100; tag > 100; tag--)
        {
            if (tag < 2100)
            {
                sb.Append(',');
            }
            sb.Append(CultureInfo.InvariantCulture, $"\"{tag}\":\"AQ==\"");
        }
        sb.Append('}');
        GreetRequest parsed = GreetRequest.FromJson(sb.ToString());
        Assert.Equal(2000, parsed.UnknownFields.Count);
        Assert.Equal(101, parsed.UnknownFields[0].Key);
        Assert.Equal(2100, parsed.UnknownFields[^1].Key);
        Assert.Throws<PacketException>(() => GreetRequest.FromJson("{\"200\":\"AQ==\",\"100\":\"AQ==\",\"200\":\"Ag==\"}"));

        // Rejects leading '+' on quoted 64-bit and 128-bit JSON integers.
        Assert.Throws<PacketException>(() => IntegerFields.FromJson(
            "{\"one\":0,\"two\":0,\"three\":0,\"four\":\"+1\",\"five\":\"0\",\"six\":0,\"seven\":0,\"eight\":0,\"nine\":\"0\",\"ten\":\"0\"}"));
        Assert.Throws<PacketException>(() => IntegerFields.FromJson(
            "{\"one\":0,\"two\":0,\"three\":0,\"four\":\"0\",\"five\":\"+1\",\"six\":0,\"seven\":0,\"eight\":0,\"nine\":\"0\",\"ten\":\"0\"}"));
        Assert.Throws<PacketException>(() => IntegerFields.FromJson(
            "{\"one\":0,\"two\":0,\"three\":0,\"four\":\"0\",\"five\":\"0\",\"six\":0,\"seven\":0,\"eight\":0,\"nine\":\"+1\",\"ten\":\"0\"}"));

        // Exact f16 shortest decimal on asymmetric powers of 2.
        Assert.Equal(1.0, F16Codec.ToShortestDouble((Half)1.0));
        Assert.Equal(2.0, F16Codec.ToShortestDouble((Half)2.0));
        Assert.Equal(0.0001221, F16Codec.ToShortestDouble(BitConverter.UInt16BitsToHalf(0x0800)));

        // Full-precision f128 parsing past 1000 digits with sticky rounding.
        string longFraction = "1." + new string('0', 11_700) + "5";
        Assert.Equal(Float128.FromDouble(1.0), Float128.Parse(longFraction));
        Assert.Equal(Float128.FromDouble(1.0), Float128.Parse("0." + new string('0', 20_000) + "1e20001"));

        // Leading-zero fixed decimal and bigint parsing.
        Assert.Equal(125L, Packet.FromJson<Price, PriceCodec>(
            Encoding.UTF8.GetBytes("\"" + new string('0', 5000) + "1.25\"")).Scaled);
        Assert.Equal(BigInteger.One, Packet.FromJson<BigInteger, BigIntCodec>(
            Encoding.UTF8.GetBytes("\"" + new string('0', 5000) + "1\"")));
    }

    private readonly struct Len4 : IArrayLength
    {
        public static int Length => 4;
    }

    private sealed class StubHandler(
        Func<HttpRequestMessage, CancellationToken, Task<HttpResponseMessage>> send)
        : HttpMessageHandler
    {
        protected override Task<HttpResponseMessage> SendAsync(
            HttpRequestMessage request, CancellationToken cancellationToken)
        {
            return send(request, cancellationToken);
        }
    }

    private sealed class TrackingStream(byte[] data) : MemoryStream(data)
    {
        public bool WasRead { get; private set; }

        public override ValueTask<int> ReadAsync(
            Memory<byte> buffer, CancellationToken cancellationToken = default)
        {
            WasRead = true;
            return base.ReadAsync(buffer, cancellationToken);
        }
    }
}
