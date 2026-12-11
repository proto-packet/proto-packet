using System;
using System.Collections.Generic;
using System.Net.Http;
using System.Net.Http.Headers;
using System.Text;
using System.Text.Unicode;
using System.Threading;
using System.Threading.Tasks;

namespace ProtoPacket.Services;

/// <summary>
/// A transport that calls a service over HTTP, like a <see cref="ServiceRouter"/> serves it.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>Each call is a <c>POST</c> of its request to <c>{url}/{name}/{call}</c>.</item>
/// <item>The content type of a call is the media type of the format.</item>
/// <item>An error is the reason of its status, with the body after its reason phrase as its detail.</item>
/// <item>A status that isn't a reason is a <c>Transport</c> error.</item>
/// </list>
/// </remarks>
public sealed class HttpTransport : ITransport
{
    /// <summary>
    /// The client of the transports that aren't given one.
    /// </summary>
    private static readonly HttpClient SharedClient = new HttpClient();

    /// <summary>
    /// The client that sends the calls.
    /// </summary>
    private readonly HttpClient _client;

    /// <summary>
    /// The URL of the services, without a trailing <c>/</c>.
    /// </summary>
    private readonly string _url;

    /// <summary>
    /// The headers of every call.
    /// </summary>
    private readonly KeyValuePair<string, string>[] _headers;

    /// <summary>
    /// The format of the requests and the responses.
    /// </summary>
    private readonly Format _format;

    /// <summary>
    /// Creates a new transport of the services at the <paramref name="url"/>.
    /// </summary>
    /// <remarks>
    /// The transports created with this share one client.
    /// </remarks>
    /// <param name="url">The URL of the services. (ex: <c>https://example.com/api</c>)</param>
    public HttpTransport(Uri url)
        : this(SharedClient, url)
    {
    }

    /// <summary>
    /// Creates a new transport of the services at the <paramref name="url"/>, which calls with the client.
    /// </summary>
    /// <param name="client">The client that sends the calls.</param>
    /// <param name="url">The URL of the services. (ex: <c>https://example.com/api</c>)</param>
    public HttpTransport(HttpClient client, Uri url)
    {
        ArgumentNullException.ThrowIfNull(client);
        ArgumentNullException.ThrowIfNull(url);
        _client = client;
        _url = url.AbsoluteUri.TrimEnd('/');
        _headers = [];
        _format = Format.Binary;
    }

    /// <summary>
    /// Creates a new transport with a client, a URL without a trailing <c>/</c>, headers and a format.
    /// </summary>
    private HttpTransport(
        HttpClient client, string url, KeyValuePair<string, string>[] headers, Format format)
    {
        _client = client;
        _url = url;
        _headers = headers;
        _format = format;
    }

    /// <inheritdoc/>
    public Format Format => _format;

    /// <summary>
    /// Gets a copy of this transport that sets a header for every call. (ex: <c>Authorization</c>)
    /// </summary>
    /// <param name="name">The name of the header.</param>
    /// <param name="value">The value of the header.</param>
    /// <exception cref="ArgumentException">The header isn't a header of a request.</exception>
    public HttpTransport WithHeader(string name, string value)
    {
        ArgumentNullException.ThrowIfNull(name);
        ArgumentNullException.ThrowIfNull(value);
        using HttpRequestMessage message = new HttpRequestMessage();
        if (!message.Headers.TryAddWithoutValidation(name, value))
        {
            throw new ArgumentException($"{name} isn't a header of a request", nameof(name));
        }
        return new HttpTransport(_client, _url, [.. _headers, new(name, value)], _format);
    }

    /// <summary>
    /// Gets a copy of this transport in the <paramref name="format"/>, which is binary by default.
    /// </summary>
    public HttpTransport WithFormat(Format format)
    {
        return new HttpTransport(_client, _url, _headers, format);
    }

    /// <inheritdoc/>
    public async Task<byte[]> CallAsync(
        string service,
        string call,
        ReadOnlyMemory<byte> request,
        CancellationToken cancellationToken)
    {
        Uri target = new Uri($"{_url}/{service}/{call}");
        using HttpRequestMessage message = new HttpRequestMessage(HttpMethod.Post, target);
        foreach ((string name, string value) in _headers)
        {
            message.Headers.TryAddWithoutValidation(name, value);
        }
        message.Content = new ReadOnlyMemoryContent(request);
        message.Content.Headers.ContentType = new MediaTypeHeaderValue(_format.MediaType);
        try
        {
            using HttpResponseMessage response = await _client
                .SendAsync(message, cancellationToken)
                .ConfigureAwait(false);
            byte[] body = await response.Content
                .ReadAsByteArrayAsync(cancellationToken)
                .ConfigureAwait(false);
            int status = (int)response.StatusCode;
            return status == 200 ? body : throw StatusError(status, body);
        }
        catch (HttpRequestException exception)
        {
            throw TransportError(exception);
        }
        catch (TaskCanceledException exception) when (!cancellationToken.IsCancellationRequested)
        {
            throw TransportError(exception);
        }
    }

    /// <summary>
    /// Gets the error of a response with the <paramref name="status"/> and the <paramref name="body"/>.
    /// </summary>
    private static ClientException StatusError(int status, byte[] body)
    {
        if (ServiceErrorReason.FromStatusCode(status) is not ServiceErrorReason reason)
        {
            return new ClientException(ClientErrorKind.Transport, $"unexpected status: {status}");
        }
        string? detail = null;
        if (Utf8.IsValid(body))
        {
            string text = Encoding.UTF8.GetString(body);
            string prefix = $"{reason.ReasonPhrase}: ";
            if (text.StartsWith(prefix, StringComparison.Ordinal))
            {
                detail = text[prefix.Length..];
            }
        }
        return new ClientException(new ServiceException(reason, detail));
    }

    /// <summary>
    /// Gets the error of a call that didn't reach the service, or whose response didn't come back.
    /// </summary>
    private static ClientException TransportError(Exception exception)
    {
        string message = $"transport error: {exception.Message}";
        return new ClientException(ClientErrorKind.Transport, message, exception);
    }
}
