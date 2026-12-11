using System;
using System.Threading;
using System.Threading.Tasks;

namespace ProtoPacket.Services;

/// <summary>
/// A transport of the calls of a client, which sends a call to its service and gets its response.
/// </summary>
/// <remarks>
/// The request and the response are in the format of the transport.
/// </remarks>
public interface ITransport
{
    /// <summary>
    /// Gets the format of the requests and the responses, which is binary unless the transport says.
    /// </summary>
    Format Format => Format.Binary;

    /// <summary>
    /// Calls the <paramref name="call"/> of the <paramref name="service"/> with the request.
    /// </summary>
    /// <param name="service">The name of the service. (ex: <c>services.Greeter</c>)</param>
    /// <param name="call">The name of the call. (ex: <c>greet</c>)</param>
    /// <param name="request">The encoded request.</param>
    /// <param name="cancellationToken">The token that cancels the call.</param>
    /// <returns>The encoded response.</returns>
    /// <exception cref="ClientException">
    /// <list type="bullet">
    /// <item><c>Transport</c>: the call didn't reach the service, or its response didn't come back.</item>
    /// <item><c>Service</c>: the service answered with an error.</item>
    /// </list>
    /// </exception>
    Task<byte[]> CallAsync(
        string service,
        string call,
        ReadOnlyMemory<byte> request,
        CancellationToken cancellationToken);
}
