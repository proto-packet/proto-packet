using System;
using System.Collections.Concurrent;
using System.Linq;
using System.Net.Http;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Hosting;
using Microsoft.Extensions.Logging;
using ProtoPacket.AspNetCore;
using ProtoPacket.Services;
using ProtoPacket.Test.Services;
using ProtoPacket.Test.Structs.Nested;
using Xunit;
using static ProtoPacket.Test.Tests.ServiceTests;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the routers of services served by ASP.NET Core, through their HTTP clients.
/// </summary>
public class AspNetCoreTests
{
    [Fact]
    public async Task ServesCalls()
    {
        using Logs logs = new Logs();
        await using WebApplication app = await Serve(logs, endpoints =>
        {
            GreeterService<NoContext> greeter = new GreeterService<NoContext>(new TestGreeter());
            endpoints.MapGroup("/api").MapProtoPacket(new ServiceRouter(greeter));
            NamesService<uint> adding = new NamesService<uint>(new AddingNames());
            ServiceRouter<uint> authorized = new ServiceRouter<uint>(new NumberKeys(), adding);
            endpoints.MapGroup("/keyed").MapProtoPacket(authorized);
        });
        string url = app.Urls.First();
        using HttpClient http = new HttpClient();
        CancellationToken none = CancellationToken.None;

        // a call in each format, under the prefix of its group
        HttpTransport transport = new HttpTransport(http, new Uri($"{url}/api"));
        Point point = new Point { X = 1, Y = 2 };
        foreach (Format format in Enum.GetValues<Format>())
        {
            HttpTransport formatted = transport.WithFormat(format);
            GreeterClient client = new GreeterClient(formatted);
            GreetResponse response = await client.GreetAsync(new GreetRequest { Name = "Ada" }, none);
            Assert.Equal("Hello, Ada!", response.Greeting);
            Assert.Equal(new Point { X = 2, Y = 3 }, await client.StepAsync(point, none));
            Assert.Equal(6UL, await client.SumAsync([1, 2, 3], none));

            // an error of the call, and a request that isn't valid, with its detail
            Task<GreetResponse> nameless = client.GreetAsync(new GreetRequest(), none);
            Assert.Equal(ServiceErrorReason.BadRequest, await Reason(nameless));
            byte[] brace = "{"u8.ToArray();
            ServiceException error = await ServiceError(
                formatted.CallAsync("services.Greeter", "step", brace, none));
            Assert.Equal(ServiceErrorReason.BadRequest, error.Reason);
            Assert.NotNull(error.Detail);
        }

        // a call the router doesn't have, and another method
        byte[] empty = [];
        Task<byte[]> missing = transport.CallAsync("services.Greeter", "missing", empty, none);
        Assert.Equal(ServiceErrorReason.NotFound, await Reason(missing));
        Uri step = new Uri($"{url}/api/services.Greeter/step");
        using HttpResponseMessage get = await http.GetAsync(step);
        Assert.Equal(405, (int)get.StatusCode);
        Assert.Equal("Method Not Allowed", await get.Content.ReadAsStringAsync());

        // the headers of a call go to the authorizer
        HttpTransport keyed = new HttpTransport(http, new Uri($"{url}/keyed"));
        NamesClient names = new NamesClient(keyed.WithHeader("Authorization", "10"));
        Assert.Equal(11U, await names.TypeAsync(1, none));
        Assert.Equal(ServiceErrorReason.Forbidden, await Reason(names.NewAsync(1, none)));
        Task<uint> unkeyed = new NamesClient(keyed).TypeAsync(1, none);
        Assert.Equal(ServiceErrorReason.Unauthorized, await Reason(unkeyed));
        Assert.Empty(logs.Entries);
    }

    [Fact]
    public async Task LogsExceptions()
    {
        using Logs logs = new Logs();
        await using WebApplication app = await Serve(logs, endpoints =>
        {
            NamesService<NoContext> names = new NamesService<NoContext>(new BrokenNames());
            endpoints.MapProtoPacket(new ServiceRouter(names));
        });
        using HttpClient http = new HttpClient();

        // an exception that isn't a service exception is a 500 without its message, and is logged
        HttpTransport transport = new HttpTransport(http, new Uri(app.Urls.First()));
        NamesClient client = new NamesClient(transport);
        Task<uint> broken = client.SelfAsync(1, CancellationToken.None);
        ServiceException error = await ServiceError(broken);
        Assert.Equal(ServiceErrorReason.InternalServerError, error.Reason);
        Assert.Null(error.Detail);
        (string category, LogLevel level, string message, Exception? exception) =
            Assert.Single(logs.Entries);
        Assert.Equal("ProtoPacket.AspNetCore.ProtoPacketEndpointRouteBuilderExtensions", category);
        Assert.Equal(LogLevel.Error, level);
        Assert.Equal("The call /services.Names/self failed.", message);
        Assert.Equal("broken", Assert.IsType<InvalidOperationException>(exception).Message);
    }

    /// <summary>
    /// Serves the endpoints that the <paramref name="map"/> adds on a free port of this machine.
    /// </summary>
    /// <remarks>
    /// The errors that are logged go to the <paramref name="logs"/>.
    /// </remarks>
    private static async Task<WebApplication> Serve(Logs logs, Action<WebApplication> map)
    {
        WebApplicationBuilder builder = WebApplication.CreateSlimBuilder();
        builder.WebHost.UseUrls("http://127.0.0.1:0");
        builder.Logging.ClearProviders();
        builder.Logging.AddProvider(logs);
        WebApplication app = builder.Build();
        map(app);
        await app.StartAsync();
        return app;
    }

    /// <summary>
    /// Gets the reason of the service error that the <paramref name="task"/> of a client fails with.
    /// </summary>
    private static async Task<ServiceErrorReason> Reason<T>(Task<T> task)
    {
        return (await ServiceError(task)).Reason;
    }

    /// <summary>
    /// Gets the service error that the <paramref name="task"/> of a client fails with.
    /// </summary>
    private static async Task<ServiceException> ServiceError<T>(Task<T> task)
    {
        ClientException error = await Assert.ThrowsAsync<ClientException>(() => task);
        Assert.Equal(ClientErrorKind.Service, error.Kind);
        ServiceException? serviceError = error.ServiceError;
        Assert.NotNull(serviceError);
        return serviceError;
    }

    /// <summary>
    /// The logger provider of the tests, which keeps the entries of the errors that are logged.
    /// </summary>
    private sealed class Logs : ILoggerProvider
    {
        /// <summary>
        /// Gets the category, the level, the message and the exception of each entry.
        /// </summary>
        public ConcurrentQueue<(string, LogLevel, string, Exception?)> Entries { get; } =
            new ConcurrentQueue<(string, LogLevel, string, Exception?)>();

        public ILogger CreateLogger(string categoryName)
        {
            return new Logger(this, categoryName);
        }

        public void Dispose()
        {
        }

        /// <summary>
        /// The logger of a category, which keeps its entries of errors in the <paramref name="logs"/>.
        /// </summary>
        private sealed class Logger(Logs logs, string category) : ILogger
        {
            public IDisposable? BeginScope<TState>(TState state)
                where TState : notnull
            {
                return null;
            }

            public bool IsEnabled(LogLevel logLevel)
            {
                return logLevel >= LogLevel.Error;
            }

            public void Log<TState>(
                LogLevel logLevel,
                EventId eventId,
                TState state,
                Exception? exception,
                Func<TState, Exception?, string> formatter)
            {
                if (IsEnabled(logLevel))
                {
                    logs.Entries.Enqueue((category, logLevel, formatter(state, exception), exception));
                }
            }
        }
    }
}
