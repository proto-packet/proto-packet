using System;
using System.Collections.Generic;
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
/// <item>A format that isn't supported is <c>UnsupportedMediaType</c>.</item>
/// <item>An error is its status, with its reason phrase and its detail as the body.</item>
/// <item>Any other exception is an internal server error, without its message.</item>
/// </list>
/// </remarks>
public sealed class ServiceRouter
{
    /// <summary>
    /// The start of the query parameter with the name of the format of a call.
    /// </summary>
    private const string FormatParam = "fmt=";

    /// <summary>
    /// The content type of an error.
    /// </summary>
    private const string ErrorType = "text/plain; charset=utf-8";

    /// <summary>
    /// The service and the name of each call, by its path.
    /// </summary>
    private readonly Dictionary<string, (IService Service, string Call)> _calls =
        new Dictionary<string, (IService Service, string Call)>(StringComparer.Ordinal);

    /// <summary>
    /// Creates a new router of the calls of the <paramref name="services"/>.
    /// </summary>
    /// <exception cref="ArgumentException">Two calls have the same path.</exception>
    public ServiceRouter(params IService[] services)
    {
        ArgumentNullException.ThrowIfNull(services);
        foreach (IService service in services)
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
    /// A path that isn't a call is <c>NotFound</c>, and another method is <c>MethodNotAllowed</c>.
    /// </remarks>
    public async Task<HttpReply> RouteAsync(
        string method,
        string path,
        string? query,
        string? contentType,
        ReadOnlyMemory<byte> body,
        CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(path);
        if (!_calls.TryGetValue(path, out (IService Service, string Call) target))
        {
            return Error(ServiceErrorReason.NotFound, null);
        }
        if (method != "POST")
        {
            return Error(ServiceErrorReason.MethodNotAllowed, null);
        }
        if (CallFormat(query, contentType) is not Format format)
        {
            return Error(ServiceErrorReason.UnsupportedMediaType, null);
        }
        try
        {
            byte[] response = await target.Service
                .HandleAsync(target.Call, format, body, cancellationToken)
                .ConfigureAwait(false);
            return new HttpReply(200, format.MediaType, response);
        }
        catch (ServiceException exception)
        {
            return Error(exception.Reason, exception.Detail);
        }
        catch (Exception)
        {
            return Error(ServiceErrorReason.InternalServerError, null);
        }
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
    /// Gets the reply of the error with the <paramref name="reason"/> and a detail.
    /// </summary>
    private static HttpReply Error(ServiceErrorReason reason, string? detail)
    {
        string body = detail is null ? reason.ReasonPhrase : $"{reason.ReasonPhrase}: {detail}";
        return new HttpReply(reason.StatusCode, ErrorType, Encoding.UTF8.GetBytes(body));
    }
}
