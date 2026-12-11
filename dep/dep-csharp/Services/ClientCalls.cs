using System;
using System.Threading;
using System.Threading.Tasks;
using ProtoPacket.Codecs;

namespace ProtoPacket.Services;

/// <summary>
/// The requests and the responses of the calls of clients, in the binary format.
/// </summary>
/// <remarks>
/// The clients of the generated code make their calls with these.
/// </remarks>
public static class ClientCalls
{
    /// <summary>
    /// Encodes the <paramref name="request"/> of a call.
    /// </summary>
    /// <exception cref="ClientException"><c>InvalidRequest</c>: the request can't be encoded.</exception>
    public static byte[] EncodeRequest<T, TCodec>(T request)
        where TCodec : ICodec<T>
    {
        try
        {
            return Packet.Encode<T, TCodec>(request);
        }
        catch (PacketException exception)
        {
            string message = $"invalid request: {exception.Message}";
            throw new ClientException(ClientErrorKind.InvalidRequest, message, exception);
        }
    }

    /// <summary>
    /// Decodes the <paramref name="response"/> of a call.
    /// </summary>
    /// <exception cref="ClientException">
    /// <c>InvalidResponse</c>: the response isn't a value of the type.
    /// </exception>
    public static T DecodeResponse<T, TCodec>(ReadOnlySpan<byte> response)
        where TCodec : ICodec<T>
    {
        try
        {
            return Packet.Decode<T, TCodec>(response);
        }
        catch (PacketException exception)
        {
            string message = $"invalid response: {exception.Message}";
            throw new ClientException(ClientErrorKind.InvalidResponse, message, exception);
        }
    }

    /// <summary>
    /// Makes the <paramref name="call"/> of the <paramref name="service"/> through the transport.
    /// </summary>
    /// <param name="transport">The transport.</param>
    /// <param name="service">The name of the service. (ex: <c>services.Greeter</c>)</param>
    /// <param name="call">The name of the call. (ex: <c>greet</c>)</param>
    /// <param name="request">The request.</param>
    /// <param name="cancellationToken">The token that cancels the call.</param>
    /// <returns>The response.</returns>
    /// <exception cref="ClientException">The call fails.</exception>
    public static async Task<TResponse> CallAsync<
        TRequest, TRequestCodec, TResponse, TResponseCodec>(
        ITransport transport,
        string service,
        string call,
        TRequest request,
        CancellationToken cancellationToken)
        where TRequestCodec : ICodec<TRequest>
        where TResponseCodec : ICodec<TResponse>
    {
        ArgumentNullException.ThrowIfNull(transport);
        byte[] encoded = EncodeRequest<TRequest, TRequestCodec>(request);
        byte[] response = await transport
            .CallAsync(service, call, encoded, cancellationToken)
            .ConfigureAwait(false);
        return DecodeResponse<TResponse, TResponseCodec>(response);
    }
}
