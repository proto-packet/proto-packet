using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using ProtoPacket.Services;
using ProtoPacket.Test.Tests.Support;
using Xunit;

namespace ProtoPacket.Fuzz;

/// <summary>
/// The <c>router</c> target: any query, content type and body as the HTTP request of each call.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A value is a line with the query, a line with the content type, then the body.</item>
/// <item>The format is the <c>fmt</c> parameter, then the content type, then binary.</item>
/// <item>The reply is the one the service gives for the format, whether the body is streamed or not.</item>
/// <item>A call that isn't authorized fails before its format is checked.</item>
/// </list>
/// </remarks>
internal static class RouterTarget
{
    /// <summary>
    /// The token that the authorizer accepts.
    /// </summary>
    private const string ValidToken = "Bearer ok";

    private static readonly ServiceRouter Router = new ServiceRouter(FuzzServices.All);

    private static readonly ServiceRouter<NoContext> AuthorizedRouter =
        new ServiceRouter<NoContext>(new TokenAuthorizer(), FuzzServices.All);

    /// <summary>
    /// Gets the check of each call, by its path.
    /// </summary>
    public static Dictionary<string, Action<byte[]>> Checks()
    {
        return FuzzServices.All
            .SelectMany(service => service.Calls, (service, call) => (service, call))
            .ToDictionary<(IService<NoContext> Service, string Call), string, Action<byte[]>>(
                target => $"{target.Service.Name}/{target.Call}",
                target => value => Check(target.Service, target.Call, value));
    }

    private static void Check(IService<NoContext> service, string call, byte[] value)
    {
        (string query, byte[] rest) = Line(value);
        (string contentType, byte[] body) = Line(rest);
        // HTTP can't send a header with a control character other than a tab
        if (contentType.Any(c => c != '\t' && char.IsControl(c) && char.IsAscii(c)))
        {
            return;
        }
        string path = $"/{service.Name}/{call}";
        Reply expected = Expected(service, call, query, contentType, body);
        Assert.Equal(expected, Route(Router, "POST", path, query, contentType, null, body));
        Assert.Equal(expected, Route(AuthorizedRouter, "POST", path, query, contentType, ValidToken, body));
        Assert.Equal(
            Reply.Of(ServiceErrorReason.Unauthorized),
            Route(AuthorizedRouter, "POST", path, query, contentType, null, body));
        string wrongToken = contentType == ValidToken ? "Bearer wrong" : contentType;
        Assert.Equal(
            Reply.Of(ServiceErrorReason.Forbidden),
            Route(AuthorizedRouter, "POST", path, query, contentType, wrongToken, body));

        // the text is the name of a call and the method too
        if (!service.Calls.Contains(query))
        {
            Assert.Equal(
                Reply.Of(ServiceErrorReason.NotFound),
                Route(Router, "POST", $"/{service.Name}/{query}", query, contentType, null, body));
        }
        if (contentType != "POST")
        {
            Assert.Equal(
                Reply.Of(ServiceErrorReason.MethodNotAllowed),
                Route(Router, contentType, path, query, contentType, null, body));
        }
    }

    /// <summary>
    /// Splits the <paramref name="value"/> after its first line, whose bytes are each a character like in a header.
    /// </summary>
    private static (string Line, byte[] Remaining) Line(byte[] value)
    {
        int end = Array.IndexOf(value, (byte)'\n');
        return end < 0
            ? (Encoding.Latin1.GetString(value), [])
            : (Encoding.Latin1.GetString(value, 0, end), value[(end + 1)..]);
    }

    /// <summary>
    /// Gets the reply that the router must give, which is the response or the error of the service.
    /// </summary>
    private static Reply Expected(
        IService<NoContext> service, string call, string query, string contentType, byte[] body)
    {
        if (ExpectedFormat(query, contentType) is not Format format)
        {
            return Reply.Of(ServiceErrorReason.UnsupportedMediaType);
        }
        (byte[]? response, ServiceException? error) = FuzzServices.Handle(service, call, format, body);
        return response is null
            ? Reply.Of(error!.Reason, error.Detail)
            : new Reply(200, format.MediaType, Forms.Hex(response));
    }

    /// <summary>
    /// Gets the format that the router must pick, or <c>null</c> if it isn't supported.
    /// </summary>
    /// <remarks>
    /// The case and the parameters of a media type are ignored.
    /// </remarks>
    private static Format? ExpectedFormat(string query, string contentType)
    {
        foreach (string parameter in query.Split('&'))
        {
            if (parameter.Split('=', 2) is ["fmt", string name])
            {
                return name == "binary" ? Format.Binary : name == "json" ? Format.Json : null;
            }
        }
        if (contentType.Length == 0)
        {
            return Format.Binary;
        }
        return contentType.Split(';')[0].Trim(' ', '\t').ToLowerInvariant() switch
        {
            "application/octet-stream" => Format.Binary,
            "application/json" => Format.Json,
            _ => null,
        };
    }

    /// <summary>
    /// Routes a request with its body in memory and as a stream, which must get the same reply.
    /// </summary>
    /// <remarks>
    /// A query or a content type that is empty isn't sent.
    /// </remarks>
    private static Reply Route(
        ServiceRouter<NoContext> router,
        string method,
        string path,
        string query,
        string contentType,
        string? token,
        byte[] body)
    {
        Dictionary<string, string> headers = [];
        if (contentType.Length > 0)
        {
            headers["content-type"] = contentType;
        }
        if (token is not null)
        {
            headers["authorization"] = token;
        }
        HttpRequestHead head = new HttpRequestHead(
            method, path, query.Length == 0 ? null : $"?{query}", headers);
        CancellationToken none = CancellationToken.None;
        using MemoryStream stream = new MemoryStream(body);
        Reply streamed = Reply.Of(
            router.RouteAsync(head, stream, body.Length, none).GetAwaiter().GetResult());
        Reply reply = Reply.Of(router.RouteAsync(head, body, none).GetAwaiter().GetResult());
        Assert.Equal(reply, streamed);
        return reply;
    }

    /// <summary>
    /// A reply of the router, whose body is hex.
    /// </summary>
    private sealed record Reply(int Status, string ContentType, string Body)
    {
        /// <summary>
        /// Gets the parts of the <paramref name="reply"/>, which must not answer an exception.
        /// </summary>
        public static Reply Of(HttpReply reply)
        {
            Assert.Null(reply.Exception);
            return new Reply(reply.StatusCode, reply.ContentType, Forms.Hex(reply.Body));
        }

        /// <summary>
        /// Gets the reply of an error.
        /// </summary>
        public static Reply Of(ServiceErrorReason reason, string? detail = null)
        {
            string body = detail is null ? reason.ReasonPhrase : $"{reason.ReasonPhrase}: {detail}";
            return new Reply(reason.StatusCode, "text/plain; charset=utf-8", Forms.Hex(Encoding.UTF8.GetBytes(body)));
        }
    }

    /// <summary>
    /// An authorizer that checks the token of the <c>Authorization</c> header.
    /// </summary>
    private sealed class TokenAuthorizer : IAuthorizer<NoContext>
    {
        public Task<NoContext> AuthorizeAsync(
            string service, string call, HttpRequestHead request, CancellationToken cancellationToken)
        {
            if (!request.Headers.TryGetValue("Authorization", out string? token))
            {
                throw new ServiceException(ServiceErrorReason.Unauthorized);
            }
            return token == ValidToken
                ? Task.FromResult(default(NoContext))
                : throw new ServiceException(ServiceErrorReason.Forbidden);
        }
    }
}
