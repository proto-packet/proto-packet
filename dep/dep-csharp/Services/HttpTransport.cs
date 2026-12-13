using System;
using System.Collections.Generic;
using System.IO;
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
    /// The default maximum response body size in bytes.
    /// </summary>
    public const int DefaultMaxResponseBytes = 64 * 1024 * 1024;

    /// <summary>
    /// The chunk size for streaming response bodies.
    /// </summary>
    private const int BufferSize = 8 * 1024;

    /// <summary>
    /// The client of the transports that aren't given one.
    /// </summary>
    private static readonly HttpClient SharedClient = new HttpClient(
        new SocketsHttpHandler
        {
            AllowAutoRedirect = false,
            ConnectTimeout = TimeSpan.FromSeconds(10),
        })
    {
        Timeout = TimeSpan.FromSeconds(30),
    };

    /// <summary>
    /// The client that sends the calls.
    /// </summary>
    private readonly HttpClient _client;

    /// <summary>
    /// The base URL of the services.
    /// </summary>
    private readonly Uri _url;

    /// <summary>
    /// The headers of every call.
    /// </summary>
    private readonly KeyValuePair<string, string>[] _headers;

    /// <summary>
    /// The format of the requests and the responses.
    /// </summary>
    private readonly Format _format;

    /// <summary>
    /// The maximum response body size in bytes.
    /// </summary>
    private readonly int _maxResponseBytes;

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
        if (!url.IsAbsoluteUri
            || (url.Scheme != Uri.UriSchemeHttp && url.Scheme != Uri.UriSchemeHttps))
        {
            throw new ArgumentException("the URL must be an absolute http or https URI", nameof(url));
        }
        _client = client;
        _url = url;
        _headers = [];
        _format = Format.Binary;
        _maxResponseBytes = DefaultMaxResponseBytes;
    }

    /// <summary>
    /// Creates a new transport with a client, a base URL, headers, a format and a response byte limit.
    /// </summary>
    private HttpTransport(
        HttpClient client,
        Uri url,
        KeyValuePair<string, string>[] headers,
        Format format,
        int maxResponseBytes)
    {
        _client = client;
        _url = url;
        _headers = headers;
        _format = format;
        _maxResponseBytes = maxResponseBytes;
    }

    /// <inheritdoc/>
    public Format Format => _format;

    /// <summary>
    /// Gets the maximum response body size in bytes.
    /// </summary>
    public int MaxResponseBytes => _maxResponseBytes;

    /// <summary>
    /// Gets a copy of this transport that sets a header for every call. (ex: <c>Authorization</c>)
    /// </summary>
    /// <param name="name">The name of the header.</param>
    /// <param name="value">The value of the header.</param>
    /// <exception cref="ArgumentException">The header isn't a valid header of a request.</exception>
    public HttpTransport WithHeader(string name, string value)
    {
        ArgumentNullException.ThrowIfNull(name);
        ArgumentNullException.ThrowIfNull(value);
        if (!IsValidHeaderName(name))
        {
            throw new ArgumentException($"invalid header name: {name}", nameof(name));
        }
        if (!IsValidHeaderValue(value))
        {
            throw new ArgumentException("invalid header value", nameof(value));
        }
        using HttpRequestMessage message = new HttpRequestMessage();
        if (!message.Headers.TryAddWithoutValidation(name, value))
        {
            throw new ArgumentException($"{name} isn't a header of a request", nameof(name));
        }
        List<KeyValuePair<string, string>> headers = new List<KeyValuePair<string, string>>(_headers.Length + 1);
        foreach (KeyValuePair<string, string> entry in _headers)
        {
            if (!string.Equals(entry.Key, name, StringComparison.OrdinalIgnoreCase))
            {
                headers.Add(entry);
            }
        }
        headers.Add(new KeyValuePair<string, string>(name, value));
        return new HttpTransport(_client, _url, [.. headers], _format, _maxResponseBytes);
    }

    /// <summary>
    /// Gets a copy of this transport in the <paramref name="format"/>, which is binary by default.
    /// </summary>
    public HttpTransport WithFormat(Format format)
    {
        if (format is not (Format.Binary or Format.Json))
        {
            throw new ArgumentOutOfRangeException(nameof(format));
        }
        return new HttpTransport(_client, _url, _headers, format, _maxResponseBytes);
    }

    /// <summary>
    /// Gets a copy of this transport with the maximum response body size in bytes.
    /// </summary>
    public HttpTransport WithMaxResponseBytes(int maxResponseBytes)
    {
        ArgumentOutOfRangeException.ThrowIfNegative(maxResponseBytes);
        return new HttpTransport(_client, _url, _headers, _format, maxResponseBytes);
    }

    /// <inheritdoc/>
    public async Task<byte[]> CallAsync(
        string service,
        string call,
        ReadOnlyMemory<byte> request,
        CancellationToken cancellationToken)
    {
        Uri target = BuildUri(service, call);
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
                .SendAsync(message, HttpCompletionOption.ResponseHeadersRead, cancellationToken)
                .ConfigureAwait(false);
            byte[] body = await ReadBodyAsync(response, _maxResponseBytes, cancellationToken)
                .ConfigureAwait(false);
            int status = (int)response.StatusCode;
            return status == 200 ? body : throw StatusError(status, body);
        }
        catch (HttpRequestException exception)
        {
            throw TransportError(exception);
        }
        catch (IOException exception)
        {
            throw TransportError(exception);
        }
        catch (TaskCanceledException exception) when (!cancellationToken.IsCancellationRequested)
        {
            throw TransportError(exception);
        }
    }

    /// <summary>
    /// Builds the target URI for the <paramref name="service"/> and <paramref name="call"/>.
    /// </summary>
    private Uri BuildUri(string service, string call)
    {
        ValidateSegment(service, "service");
        ValidateSegment(call, "call");
        try
        {
            UriBuilder builder = new UriBuilder(_url);
            string basePath = builder.Path.TrimEnd('/');
            builder.Path = $"{basePath}/{service}/{call}";
            return builder.Uri;
        }
        catch (UriFormatException exception)
        {
            throw TransportError(exception);
        }
        catch (InvalidOperationException exception)
        {
            throw TransportError(exception);
        }
    }

    /// <summary>
    /// Checks that a URL path segment is safe and contains no separators or control characters.
    /// </summary>
    private static void ValidateSegment(string? segment, string label)
    {
        if (string.IsNullOrEmpty(segment) || segment == "." || segment == "..")
        {
            throw new ClientException(ClientErrorKind.Transport, $"invalid {label} segment");
        }
        foreach (char c in segment)
        {
            if (c is '/' or '\\' or '?' or '#' or '%' || c <= 0x1F || c == 0x7F)
            {
                throw new ClientException(ClientErrorKind.Transport, $"invalid {label} segment");
            }
        }
    }

    /// <summary>
    /// Checks that a header name is a non-empty RFC 9110 token.
    /// </summary>
    private static bool IsValidHeaderName(string name)
    {
        if (name.Length == 0)
        {
            return false;
        }
        foreach (char c in name)
        {
            if (c <= 0x20 || c >= 0x7F || "()<>@,;:\\\"/[]?={}".Contains(c, StringComparison.Ordinal))
            {
                return false;
            }
        }
        return true;
    }

    /// <summary>
    /// Checks that a header value contains no line breaks or control characters other than tab.
    /// </summary>
    private static bool IsValidHeaderValue(string value)
    {
        foreach (char c in value)
        {
            if ((c < 0x20 && c != '\t') || c == 0x7F)
            {
                return false;
            }
        }
        return true;
    }

    /// <summary>
    /// Reads the response body up to <paramref name="maxBytes"/> bytes.
    /// </summary>
    private static async Task<byte[]> ReadBodyAsync(
        HttpResponseMessage response, int maxBytes, CancellationToken cancellationToken)
    {
        if (response.Content.Headers.ContentLength is long contentLength && contentLength > maxBytes)
        {
            throw new ClientException(
                ClientErrorKind.Transport, $"response exceeds limit of {maxBytes} bytes");
        }
        await using Stream stream = await response.Content
            .ReadAsStreamAsync(cancellationToken)
            .ConfigureAwait(false);
        using MemoryStream output = new MemoryStream();
        byte[] buffer = new byte[BufferSize];
        int total = 0;
        while (true)
        {
            int read = await stream
                .ReadAsync(buffer, cancellationToken)
                .ConfigureAwait(false);
            if (read == 0)
            {
                break;
            }
            if (read > maxBytes - total)
            {
                throw new ClientException(
                    ClientErrorKind.Transport, $"response exceeds limit of {maxBytes} bytes");
            }
            output.Write(buffer, 0, read);
            total += read;
        }
        return output.ToArray();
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
        if (body.Length > 0 && Utf8.IsValid(body))
        {
            string text = Encoding.UTF8.GetString(body);
            string prefix = $"{reason.ReasonPhrase}: ";
            if (text.StartsWith(prefix, StringComparison.Ordinal))
            {
                detail = text[prefix.Length..];
            }
            else if (text != reason.ReasonPhrase)
            {
                detail = text;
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
