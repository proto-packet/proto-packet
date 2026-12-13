using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Threading;
using System.Threading.Tasks;

namespace ProtoPacket.Services;

/// <summary>
/// The HTTP routes of the calls of services, with no transport, so any server can serve them.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A call is a <c>POST</c> to <c>/{name}/{call}</c>. (ex: <c>/services.Greeter/step</c>)</item>
/// <item>The request is the body, and so is the response.</item>
/// <item>The <c>Content-Type</c> of the request is the format of both.</item>
/// <item>The <c>fmt</c> query parameter is the format when it is given. (ex: <c>?fmt=json</c>)</item>
/// <item>The format is binary without either.</item>
/// <item>A call is authorized first, then a format that isn't supported is <c>UnsupportedMediaType</c>.</item>
/// <item>An error is its status, with its reason phrase and its detail as the body.</item>
/// <item>Any other exception is an internal server error, without its message.</item>
/// <item>That exception is the <see cref="HttpReply.Exception"/> of the reply, for the server to log.</item>
/// </list>
/// </remarks>
/// <typeparam name="TContext">The context of a call, which every service of the router takes.</typeparam>
public class ServiceRouter<TContext>
{
    /// <summary>
    /// The default maximum request body size in bytes.
    /// </summary>
    public const int DefaultMaxRequestBytes = 2 * 1024 * 1024;

    /// <summary>
    /// The HTTP status code for a request body that exceeds the configured limit.
    /// </summary>
    private const int PayloadTooLargeStatusCode = 413;

    /// <summary>
    /// The chunk size for streaming request bodies.
    /// </summary>
    private const int BufferSize = 8 * 1024;

    /// <summary>
    /// The start of the query parameter with the name of the format of a call.
    /// </summary>
    private const string FormatParam = "fmt=";

    /// <summary>
    /// The content type of an error.
    /// </summary>
    private const string ErrorType = "text/plain; charset=utf-8";

    /// <summary>
    /// The authorizer of the calls.
    /// </summary>
    private readonly IAuthorizer<TContext> _authorizer;

    /// <summary>
    /// The service and the name of each call, by its path.
    /// </summary>
    private readonly Dictionary<string, (IService<TContext> Service, string Call)> _calls =
        new Dictionary<string, (IService<TContext> Service, string Call)>(StringComparer.Ordinal);

    /// <summary>
    /// Creates a new router of the calls of the <paramref name="services"/>.
    /// </summary>
    /// <param name="authorizer">The authorizer of the calls, which gets the context of each.</param>
    /// <param name="services">The services.</param>
    /// <exception cref="ArgumentException">Two calls have the same path.</exception>
    public ServiceRouter(IAuthorizer<TContext> authorizer, params IService<TContext>[] services)
    {
        ArgumentNullException.ThrowIfNull(authorizer);
        ArgumentNullException.ThrowIfNull(services);
        _authorizer = authorizer;
        foreach (IService<TContext> service in services)
        {
            foreach (string call in service.Calls)
            {
                string path = $"/{service.Name}/{call}";
                if (!_calls.TryAdd(path, (service, call)))
                {
                    string message = $"two calls have the path {path}";
                    throw new ArgumentException(message, nameof(services));
                }
            }
        }
    }

    /// <summary>
    /// Routes an HTTP request to its call. Gets the reply.
    /// </summary>
    /// <param name="method">The method. (ex: <c>POST</c>)</param>
    /// <param name="path">The path, without the query. (ex: <c>/services.Greeter/greet</c>)</param>
    /// <param name="query">The query, with or without its <c>?</c>, if there is one.</param>
    /// <param name="contentType">The <c>Content-Type</c> header, if there is one.</param>
    /// <param name="body">The body.</param>
    /// <param name="cancellationToken">The token that cancels the call.</param>
    /// <remarks>
    /// The <c>Content-Type</c> is the only header the authorizer gets.
    /// </remarks>
    public Task<HttpReply> RouteAsync(
        string method,
        string path,
        string? query,
        string? contentType,
        ReadOnlyMemory<byte> body,
        CancellationToken cancellationToken)
    {
        Dictionary<string, string> headers = new Dictionary<string, string>();
        if (contentType is not null)
        {
            headers.Add("Content-Type", contentType);
        }
        HttpRequestHead request = new HttpRequestHead(method, path, query, headers);
        return RouteAsync(request, body, cancellationToken);
    }

    /// <summary>
    /// Routes an HTTP request to its call. Gets the reply.
    /// </summary>
    /// <param name="request">The request, without its body.</param>
    /// <param name="body">The body.</param>
    /// <param name="cancellationToken">The token that cancels the call.</param>
    /// <remarks>
    /// <list type="bullet">
    /// <item>A path that isn't a call is <c>NotFound</c>, and another method is <c>MethodNotAllowed</c>.</item>
    /// <item>A call is authorized before its format is checked and its request is decoded.</item>
    /// </list>
    /// </remarks>
    public async Task<HttpReply> RouteAsync(
        HttpRequestHead request,
        ReadOnlyMemory<byte> body,
        CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(request);
        if (!_calls.TryGetValue(request.Path, out (IService<TContext> Service, string Call) target))
        {
            return Error(ServiceErrorReason.NotFound, null);
        }
        if (request.Method != "POST")
        {
            return Error(ServiceErrorReason.MethodNotAllowed, null);
        }
        try
        {
            TContext context = await _authorizer
                .AuthorizeAsync(target.Service.Name, target.Call, request, cancellationToken)
                .ConfigureAwait(false);
            string? contentType = request.Headers.GetValueOrDefault("Content-Type");
            if (CallFormat(request.Query, contentType) is not Format format)
            {
                return Error(ServiceErrorReason.UnsupportedMediaType, null);
            }
            byte[] response = await target.Service
                .HandleAsync(context, target.Call, format, body, cancellationToken)
                .ConfigureAwait(false);
            return new HttpReply(200, format.MediaType, response);
        }
        catch (ServiceException exception)
        {
            return Error(exception.Reason, exception.Detail);
        }
        catch (Exception exception)
        {
            return Error(ServiceErrorReason.InternalServerError, null, exception);
        }
    }

    /// <summary>
    /// Routes an HTTP request with a streamed body, using <see cref="DefaultMaxRequestBytes"/> as the limit.
    /// </summary>
    public Task<HttpReply> RouteAsync(
        HttpRequestHead request,
        Stream body,
        long? contentLength,
        CancellationToken cancellationToken)
    {
        return RouteAsync(request, body, contentLength, DefaultMaxRequestBytes, cancellationToken);
    }

    /// <summary>
    /// Routes an HTTP request with a streamed body, reading the body only after authorization and format checks.
    /// </summary>
    public async Task<HttpReply> RouteAsync(
        HttpRequestHead request,
        Stream body,
        long? contentLength,
        int maxRequestBytes,
        CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(request);
        ArgumentNullException.ThrowIfNull(body);
        ArgumentOutOfRangeException.ThrowIfNegative(maxRequestBytes);
        if (!_calls.TryGetValue(request.Path, out (IService<TContext> Service, string Call) target))
        {
            return Error(ServiceErrorReason.NotFound, null);
        }
        if (request.Method != "POST")
        {
            return Error(ServiceErrorReason.MethodNotAllowed, null);
        }
        try
        {
            TContext context = await _authorizer
                .AuthorizeAsync(target.Service.Name, target.Call, request, cancellationToken)
                .ConfigureAwait(false);
            string? contentType = request.Headers.GetValueOrDefault("Content-Type");
            if (CallFormat(request.Query, contentType) is not Format format)
            {
                return Error(ServiceErrorReason.UnsupportedMediaType, null);
            }
            if (contentLength is long declared && declared > maxRequestBytes)
            {
                return PayloadTooLarge();
            }
            using MemoryStream buffer = new MemoryStream();
            byte[] chunk = new byte[BufferSize];
            int total = 0;
            while (true)
            {
                int read = await body
                    .ReadAsync(chunk, cancellationToken)
                    .ConfigureAwait(false);
                if (read == 0)
                {
                    break;
                }
                if (read > maxRequestBytes - total)
                {
                    return PayloadTooLarge();
                }
                buffer.Write(chunk, 0, read);
                total += read;
            }
            ReadOnlyMemory<byte> bytes = total == 0
                ? ReadOnlyMemory<byte>.Empty
                : buffer.GetBuffer().AsMemory(0, total);
            byte[] response = await target.Service
                .HandleAsync(context, target.Call, format, bytes, cancellationToken)
                .ConfigureAwait(false);
            return new HttpReply(200, format.MediaType, response);
        }
        catch (ServiceException exception)
        {
            return Error(exception.Reason, exception.Detail);
        }
        catch (Exception exception)
        {
            return Error(ServiceErrorReason.InternalServerError, null, exception);
        }
    }

    /// <summary>
    /// Gets the reply for a request body that exceeds the configured byte limit.
    /// </summary>
    private static HttpReply PayloadTooLarge()
    {
        return new HttpReply(
            PayloadTooLargeStatusCode, ErrorType, Encoding.UTF8.GetBytes("Payload Too Large"));
    }

    /// <summary>
    /// Gets the format of a call from the <c>fmt</c> parameter of its query, or its content type.
    /// </summary>
    /// <returns>The format, or <c>null</c> if it isn't supported.</returns>
    private static Format? CallFormat(string? query, string? contentType)
    {
        string? name = FormatName(query);
        if (name is not null)
        {
            return Format.FromName(name);
        }
        if (contentType is null)
        {
            return Format.Binary;
        }
        string? mediaType = MediaType(contentType);
        return mediaType is null ? null : Format.FromMediaType(mediaType);
    }

    /// <summary>
    /// Gets the media type of the <paramref name="contentType"/>, without its parameters.
    /// </summary>
    /// <remarks>
    /// A parameter can have characters that aren't ASCII, so the parameters are cut off first.
    /// </remarks>
    private static string? MediaType(string contentType)
    {
        int end = contentType.IndexOf(';', StringComparison.Ordinal);
        string mediaType = end < 0 ? contentType : contentType[..end];
        return Ascii.IsValid(mediaType) ? mediaType : null;
    }

    /// <summary>
    /// Gets the value of the <c>fmt</c> parameter of the <paramref name="query"/>.
    /// </summary>
    private static string? FormatName(string? query)
    {
        if (query is null)
        {
            return null;
        }
        string parameters = query.StartsWith('?') ? query[1..] : query;
        foreach (string parameter in parameters.Split('&'))
        {
            if (parameter.StartsWith(FormatParam, StringComparison.Ordinal))
            {
                return parameter[FormatParam.Length..];
            }
        }
        return null;
    }

    /// <summary>
    /// Gets the reply of the error with the <paramref name="reason"/>, a detail and the exception it answers.
    /// </summary>
    private static HttpReply Error(
        ServiceErrorReason reason, string? detail, Exception? exception = null)
    {
        string body = detail is null ? reason.ReasonPhrase : $"{reason.ReasonPhrase}: {detail}";
        return new HttpReply(reason.StatusCode, ErrorType, Encoding.UTF8.GetBytes(body), exception);
    }
}

/// <summary>
/// The HTTP routes of the calls of services without a context, which authorizes every call.
/// </summary>
/// <remarks>
/// It is the <see cref="ServiceRouter{TContext}"/> of an authorizer with no context.
/// </remarks>
public sealed class ServiceRouter : ServiceRouter<NoContext>
{
    /// <summary>
    /// Creates a new router of the calls of the <paramref name="services"/>.
    /// </summary>
    /// <exception cref="ArgumentException">Two calls have the same path.</exception>
    public ServiceRouter(params IService<NoContext>[] services)
        : base(NoAuthorization.Instance, services)
    {
    }

    /// <summary>
    /// The authorizer of services without a context, which authorizes every call.
    /// </summary>
    private sealed class NoAuthorization : IAuthorizer<NoContext>
    {
        /// <summary>
        /// The instance that every router without a context shares.
        /// </summary>
        public static readonly NoAuthorization Instance = new NoAuthorization();

        /// <summary>
        /// The task of each call, which is authorized.
        /// </summary>
        private static readonly Task<NoContext> Authorized = Task.FromResult(default(NoContext));

        /// <inheritdoc/>
        public Task<NoContext> AuthorizeAsync(
            string service,
            string call,
            HttpRequestHead request,
            CancellationToken cancellationToken)
        {
            return Authorized;
        }
    }
}
