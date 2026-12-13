using System;
using System.Collections.Generic;

namespace ProtoPacket.Services;

/// <summary>
/// The HTTP request of a call without its body: its method, its path, its query and its headers.
/// </summary>
public sealed class HttpRequestHead
{
    /// <summary>
    /// Creates a new request head.
    /// </summary>
    /// <param name="method">The method. (ex: <c>POST</c>)</param>
    /// <param name="path">The path, without the query. (ex: <c>/services.Greeter/greet</c>)</param>
    /// <param name="query">The query, with or without its <c>?</c>, if there is one.</param>
    /// <param name="headers">The headers, with the values of a repeated header joined by commas.</param>
    public HttpRequestHead(
        string method, string path, string? query, IReadOnlyDictionary<string, string> headers)
    {
        ArgumentNullException.ThrowIfNull(method);
        ArgumentNullException.ThrowIfNull(path);
        ArgumentNullException.ThrowIfNull(headers);
        Method = method;
        Path = path;
        Query = query;
        Dictionary<string, string> copy = new Dictionary<string, string>(
            headers.Count, StringComparer.OrdinalIgnoreCase);
        foreach ((string name, string value) in headers)
        {
            copy[name] = copy.TryGetValue(name, out string? existing)
                ? $"{existing}, {value}"
                : value;
        }
        Headers = copy;
    }

    /// <summary>
    /// Gets the method. (ex: <c>POST</c>)
    /// </summary>
    public string Method { get; }

    /// <summary>
    /// Gets the path, without the query. (ex: <c>/services.Greeter/greet</c>)
    /// </summary>
    public string Path { get; }

    /// <summary>
    /// Gets the query, with or without its <c>?</c>, if there is one.
    /// </summary>
    public string? Query { get; }

    /// <summary>
    /// Gets the headers, whose names are compared ignoring case.
    /// </summary>
    public IReadOnlyDictionary<string, string> Headers { get; }
}
