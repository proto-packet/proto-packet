using System;
using System.Collections.Generic;
using System.IO;
using System.Threading.Tasks;
using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Http;
using Microsoft.AspNetCore.Routing;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Logging;
using Microsoft.Extensions.Logging.Abstractions;
using Microsoft.Extensions.Primitives;
using ProtoPacket.Services;

namespace ProtoPacket.AspNetCore;

/// <summary>
/// Maps the calls of a <see cref="ServiceRouter{TContext}"/> to ASP.NET Core endpoints.
/// </summary>
public static partial class ProtoPacketEndpointRouteBuilderExtensions
{
    /// <summary>
    /// The route pattern of the calls.
    /// </summary>
    private const string Pattern = "/{service}/{call}";

    /// <summary>
    /// Maps <c>/{service}/{call}</c> with any method to the <paramref name="router"/>.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The router gets the method, the path, the query, the headers and the body.</item>
    /// <item>The path is the call's, without the prefix of a group. (ex: <c>app.MapGroup("/api")</c>)</item>
    /// <item>An exception that the router answers with a <c>500</c> is logged as an error.</item>
    /// </list>
    /// </remarks>
    /// <param name="endpoints">The endpoints to add the route to.</param>
    /// <param name="router">The router of the calls.</param>
    /// <returns>The builder of the endpoint's conventions. (ex: <c>RequireAuthorization</c>)</returns>
    public static IEndpointConventionBuilder MapProtoPacket<TContext>(
        this IEndpointRouteBuilder endpoints, ServiceRouter<TContext> router)
    {
        ArgumentNullException.ThrowIfNull(endpoints);
        ArgumentNullException.ThrowIfNull(router);
        ILoggerFactory loggers = endpoints.ServiceProvider.GetService<ILoggerFactory>()
            ?? NullLoggerFactory.Instance;
        ILogger logger = loggers.CreateLogger(typeof(ProtoPacketEndpointRouteBuilderExtensions));
        RequestDelegate handler = context => RouteAsync(router, logger, context);
        return endpoints.Map(Pattern, handler);
    }

    /// <summary>
    /// Routes the request of the <paramref name="context"/> to its call, and writes the reply.
    /// </summary>
    private static async Task RouteAsync<TContext>(
        ServiceRouter<TContext> router, ILogger logger, HttpContext context)
    {
        HttpRequest request = context.Request;
        string path = $"/{request.RouteValues["service"]}/{request.RouteValues["call"]}";
        string? query = request.QueryString.HasValue ? request.QueryString.Value : null;
        Dictionary<string, string> headers = new Dictionary<string, string>(request.Headers.Count);
        foreach ((string name, StringValues values) in request.Headers)
        {
            headers.Add(name, values.ToString());
        }
        HttpRequestHead head = new HttpRequestHead(request.Method, path, query, headers);
        using MemoryStream body = new MemoryStream();
        await request.Body.CopyToAsync(body, context.RequestAborted).ConfigureAwait(false);
        ReadOnlyMemory<byte> bytes = body.GetBuffer().AsMemory(0, (int)body.Length);
        HttpReply reply = await router
            .RouteAsync(head, bytes, context.RequestAborted)
            .ConfigureAwait(false);
        if (reply.Exception is not null)
        {
            LogFailedCall(logger, path, reply.Exception);
        }
        HttpResponse response = context.Response;
        response.StatusCode = reply.StatusCode;
        response.ContentType = reply.ContentType;
        response.ContentLength = reply.Body.Length;
        await response.Body.WriteAsync(reply.Body, context.RequestAborted).ConfigureAwait(false);
    }

    /// <summary>
    /// Logs the <paramref name="exception"/> of the call at the <paramref name="path"/>.
    /// </summary>
    [LoggerMessage(Level = LogLevel.Error, Message = "The call {Path} failed.")]
    private static partial void LogFailedCall(ILogger logger, string path, Exception exception);
}
