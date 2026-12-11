using System;
using System.Threading;
using System.Threading.Tasks;

namespace ProtoPacket.Services;

/// <summary>
/// A transport that calls a service in this process, with the same context for every call.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A call of another service is <c>NotFound</c>.</item>
/// <item>Any exception of the service that isn't a service exception is thrown as it is.</item>
/// </list>
/// </remarks>
/// <typeparam name="TContext">The context of a call.</typeparam>
public class LocalTransport<TContext> : ITransport
{
    /// <summary>
    /// The service.
    /// </summary>
    private readonly IService<TContext> _service;

    /// <summary>
    /// The context of every call.
    /// </summary>
    private readonly TContext _context;

    /// <summary>
    /// The format of the requests and the responses.
    /// </summary>
    private readonly Format _format;

    /// <summary>
    /// Creates a new transport of the <paramref name="service"/> with the context of its calls.
    /// </summary>
    public LocalTransport(IService<TContext> service, TContext context)
    {
        ArgumentNullException.ThrowIfNull(service);
        _service = service;
        _context = context;
        _format = Format.Binary;
    }

    /// <summary>
    /// Creates a new transport with a service, the context of its calls and a format.
    /// </summary>
    private LocalTransport(IService<TContext> service, TContext context, Format format)
    {
        _service = service;
        _context = context;
        _format = format;
    }

    /// <inheritdoc/>
    public Format Format => _format;

    /// <summary>
    /// Gets a copy of this transport in the <paramref name="format"/>, which is binary by default.
    /// </summary>
    public LocalTransport<TContext> WithFormat(Format format)
    {
        return new LocalTransport<TContext>(_service, _context, format);
    }

    /// <inheritdoc/>
    public async Task<byte[]> CallAsync(
        string service,
        string call,
        ReadOnlyMemory<byte> request,
        CancellationToken cancellationToken)
    {
        if (service != _service.Name)
        {
            throw new ClientException(new ServiceException(ServiceErrorReason.NotFound));
        }
        try
        {
            return await _service
                .HandleAsync(_context, call, _format, request, cancellationToken)
                .ConfigureAwait(false);
        }
        catch (ServiceException exception)
        {
            throw new ClientException(exception);
        }
    }
}

/// <summary>
/// A transport that calls a service without a context in this process.
/// </summary>
/// <remarks>
/// It is the <see cref="LocalTransport{TContext}"/> with no context.
/// </remarks>
public sealed class LocalTransport : LocalTransport<NoContext>
{
    /// <summary>
    /// Creates a new transport of the <paramref name="service"/>.
    /// </summary>
    public LocalTransport(IService<NoContext> service)
        : base(service, default)
    {
    }
}
