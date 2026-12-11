using System;
using System.Threading;
using System.Threading.Tasks;
using ProtoPacket.Codecs;

namespace ProtoPacket.Services;

/// <summary>
/// The requests and the responses of calls, in each format.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A request or a response is any type, encoded as a value with no length.</item>
/// <item>The dispatchers of the generated code handle their calls with these.</item>
/// </list>
/// </remarks>
public static class ServiceCalls
{
    /// <summary>
    /// Decodes the <paramref name="request"/> of a call in the <paramref name="format"/>.
    /// </summary>
    /// <exception cref="ServiceException">
    /// <list type="bullet">
    /// <item><c>BadRequest</c>: the request isn't a value, with the reason as the detail.</item>
    /// <item><c>UnsupportedMediaType</c>: the format isn't a case.</item>
    /// </list>
    /// </exception>
    public static T DecodeRequest<T, TCodec>(Format format, ReadOnlySpan<byte> request)
        where TCodec : ICodec<T>
    {
        try
        {
            return format switch
            {
                Format.Binary => Packet.Decode<T, TCodec>(request),
                Format.Json => Packet.FromJson<T, TCodec>(request),
                _ => throw new ServiceException(ServiceErrorReason.UnsupportedMediaType),
            };
        }
        catch (PacketException exception)
        {
            throw new ServiceException(
                ServiceErrorReason.BadRequest, exception.Message, exception);
        }
    }

    /// <summary>
    /// Encodes the <paramref name="response"/> of a call in the <paramref name="format"/>.
    /// </summary>
    /// <exception cref="ServiceException">
    /// <list type="bullet">
    /// <item><c>InternalServerError</c>: the response can't be encoded, with the reason.</item>
    /// <item><c>UnsupportedMediaType</c>: the format isn't a case.</item>
    /// </list>
    /// </exception>
    public static byte[] EncodeResponse<T, TCodec>(Format format, T response)
        where TCodec : ICodec<T>
    {
        try
        {
            return format switch
            {
                Format.Binary => Packet.Encode<T, TCodec>(response),
                Format.Json => EncodeJson<T, TCodec>(response),
                _ => throw new ServiceException(ServiceErrorReason.UnsupportedMediaType),
            };
        }
        catch (PacketException exception)
        {
            throw new ServiceException(
                ServiceErrorReason.InternalServerError, exception.Message, exception);
        }
    }

    /// <summary>
    /// Handles a call with its context and the <paramref name="method"/> of its implementation.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The <paramref name="request"/> is decoded, and the response is encoded.</item>
    /// <item>Both are in the <paramref name="format"/>.</item>
    /// </list>
    /// </remarks>
    /// <returns>The response.</returns>
    /// <exception cref="ServiceException">The request is invalid, or the call fails.</exception>
    public static async Task<byte[]> CallAsync<
        TContext, TRequest, TRequestCodec, TResponse, TResponseCodec>(
        Func<TContext, TRequest, CancellationToken, Task<TResponse>> method,
        TContext context,
        Format format,
        ReadOnlyMemory<byte> request,
        CancellationToken cancellationToken)
        where TRequestCodec : ICodec<TRequest>
        where TResponseCodec : ICodec<TResponse>
    {
        ArgumentNullException.ThrowIfNull(method);
        TRequest value = DecodeRequest<TRequest, TRequestCodec>(format, request.Span);
        TResponse response = await method(context, value, cancellationToken).ConfigureAwait(false);
        return EncodeResponse<TResponse, TResponseCodec>(format, response);
    }

    /// <summary>
    /// Gets the task of a call that the service doesn't have, which fails with <c>NotFound</c>.
    /// </summary>
    public static Task<byte[]> NotFoundAsync()
    {
        return Task.FromException<byte[]>(new ServiceException(ServiceErrorReason.NotFound));
    }

    /// <summary>
    /// Gets the UTF-8 JSON text of the <paramref name="value"/>.
    /// </summary>
    /// <exception cref="PacketException">The value can't be written.</exception>
    internal static byte[] EncodeJson<T, TCodec>(T value)
        where TCodec : ICodec<T>
    {
        using JsonWriter writer = new JsonWriter();
        TCodec.WriteJson(writer, value, Codec.MaxLevels);
        return writer.Written.ToArray();
    }
}
