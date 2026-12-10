using System;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;

namespace ProtoPacket.Services;

/// <summary>
/// A service that a transport can serve, which handles a call with its encoded request.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>The generated code implements this with a dispatcher of the interface of a service.</item>
/// <item>The dispatcher of an <c>IGreeter</c> is a <c>GreeterService</c>.</item>
/// <item>The request and the response are encoded like any other value, with no length.</item>
/// <item>They can also be in another format.</item>
/// </list>
/// </remarks>
/// <typeparam name="TContext">
/// The context of a call, which the transport gives it. (ex: the user who made it)
/// </typeparam>
public interface IService<TContext>
{
    /// <summary>
    /// Gets the name: the mod path and the type name of the service. (ex: <c>services.Greeter</c>)
    /// </summary>
    string Name { get; }

    /// <summary>
    /// Gets the names of the calls.
    /// </summary>
    IReadOnlyList<string> Calls { get; }

    /// <summary>
    /// Handles the <paramref name="call"/> with its <paramref name="context"/> and its request.
    /// </summary>
    /// <returns>The response, in the <paramref name="format"/> of the request.</returns>
    /// <exception cref="ServiceException">
    /// <list type="bullet">
    /// <item>There is no such call, or the format isn't supported.</item>
    /// <item>The request is invalid, or the call fails.</item>
    /// </list>
    /// </exception>
    /// <remarks>
    /// Any other exception of the call is thrown as it is.
    /// </remarks>
    Task<byte[]> HandleAsync(
        TContext context,
        string call,
        Format format,
        ReadOnlyMemory<byte> request,
        CancellationToken cancellationToken);
}
