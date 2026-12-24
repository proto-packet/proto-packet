using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using ProtoPacket.Services;
using ProtoPacket.Test.Enums.Colors;
using ProtoPacket.Test.Services;
using ProtoPacket.Test.Structs.Nested;

namespace ProtoPacket.Fuzz;

/// <summary>
/// The services the fuzz targets share.
/// </summary>
internal static class FuzzServices
{
    /// <summary>
    /// The service with calls of a message, a struct, an enum and a list.
    /// </summary>
    public static readonly GreeterService<NoContext> Greeter = new GreeterService<NoContext>(new FuzzGreeter());

    /// <summary>
    /// The service with calls named like keywords and like the members of its dispatcher.
    /// </summary>
    public static readonly NamesService<NoContext> Names = new NamesService<NoContext>(new FuzzNames());

    /// <summary>
    /// The service without calls.
    /// </summary>
    public static readonly SilentService<NoContext> Silent = new SilentService<NoContext>(new FuzzSilent());

    /// <summary>
    /// Gets each service.
    /// </summary>
    public static IService<NoContext>[] All => [Greeter, Names, Silent];

    /// <summary>
    /// Handles the <paramref name="call"/> of the <paramref name="service"/> with the <paramref name="request"/>.
    /// </summary>
    /// <returns>The response or the error of the service. Any other exception is thrown.</returns>
    public static (byte[]? Response, ServiceException? Error) Handle(
        IService<NoContext> service, string call, Format format, byte[] request)
    {
        try
        {
            byte[] response = service.HandleAsync(default, call, format, request, CancellationToken.None)
                .GetAwaiter()
                .GetResult();
            return (response, null);
        }
        catch (ServiceException exception)
        {
            return (null, exception);
        }
    }

    private sealed class FuzzGreeter : IGreeter<NoContext>
    {
        public Task<GreetResponse> GreetAsync(
            NoContext context, GreetRequest request, CancellationToken cancellationToken)
        {
            string name = request.Name ?? throw new ServiceException(ServiceErrorReason.BadRequest);
            return Task.FromResult(new GreetResponse { Greeting = $"Hello, {name}!" });
        }

        public Task<Point> StepAsync(NoContext context, Point request, CancellationToken cancellationToken)
        {
            return Task.FromResult(new Point { X = unchecked(request.X + 1), Y = unchecked(request.Y + 1) });
        }

        public Task<Color?> ColorAsync(NoContext context, ushort request, CancellationToken cancellationToken)
        {
            return Task.FromResult(request == 0 ? null : (Color?)request);
        }

        public Task<ulong> SumAsync(NoContext context, List<uint> request, CancellationToken cancellationToken)
        {
            return Task.FromResult(request.Aggregate(0UL, (sum, number) => sum + number));
        }
    }

    private sealed class FuzzNames : INames<NoContext>
    {
        public Task<uint> TypeAsync(NoContext context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromResult(unchecked(request + 1));
        }

        public Task<uint> SelfAsync(NoContext context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromResult(unchecked(request + 2));
        }

        public Task<uint> HandleAsync(NoContext context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromResult(unchecked(request + 3));
        }

        public Task<uint> NewAsync(NoContext context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromResult(unchecked(request + 4));
        }
    }

    private sealed class FuzzSilent : ISilent<NoContext>;
}
