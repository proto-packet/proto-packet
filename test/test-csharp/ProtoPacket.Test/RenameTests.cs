using System.Threading;
using System.Threading.Tasks;
using ProtoPacket.Renamed.Renames;
using ProtoPacket.Services;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the elements renamed by the <c>csharp.name</c> config, which keep their names in JSON.
/// </summary>
public class RenameTests
{
    [Fact]
    public void RenamesStructs()
    {
        Vec3 value = new Vec3 { First = 1, ToJson_ = 2, FooBar = 3 };
        Assert.Equal("{\"x\":1,\"y\":2,\"fooBar\":3}", value.ToJson());
        Assert.Equal(value, Vec3.FromJson(value.ToJson()));
    }

    [Fact]
    public void RenamesMessageFields()
    {
        Labeled value = new Labeled
        {
            Title = "a",
            Coords = new Vec3 { First = 1, ToJson_ = 2, FooBar = 3 },
        };
        Assert.Equal("{\"name\":\"a\",\"coords\":{\"x\":1,\"y\":2,\"fooBar\":3}}", value.ToJson());
        Assert.Equal(value, Labeled.Decode(value.Encode()));
    }

    [Fact]
    public void RenamesEnums()
    {
        Assert.Equal(2, (ushort)Tone.Deep);
        Assert.Equal("[\"Dark\"]", Packet.ToJson<System.Collections.Generic.List<Tone>,
            Codecs.ListCodec<Tone, ToneCodec>>([Tone.Deep]));
    }

    [Fact]
    public void RenamesVariantCases()
    {
        Assert.Equal("{\"Number\":1}", new Amount.Int(1).ToJson());
        Assert.Equal("{\"Unrecognized\":2}", new Amount.Unknown(2).ToJson());
        Assert.Equal("\"Other\"", new Amount.Amount_().ToJson());
        Assert.IsType<Amount.Unknown>(Amount.FromJson("{\"Unrecognized\":2}"));
    }

    [Fact]
    public void EscapesCasesNamedLikeTheUnknownCase()
    {
        Test.Renames.Value value = new Test.Renames.Value.Unrecognized_(4);
        Assert.Equal("{\"Unrecognized\":4}", value.ToJson());
        Assert.IsType<Test.Renames.Value.Unrecognized_>(Test.Renames.Value.Decode(value.Encode()));
    }

    [Fact]
    public async Task RenamesServices()
    {
        // the name of the service and its calls are the names in the schema
        FinderService<uint> service = new FinderService<uint>(new TestFinder());
        Assert.Equal("renames.Lookup", service.Name);
        string[] calls = ["get", "context"];
        Assert.Equal(calls, service.Calls);
        byte[] request = [3, 0, 0, 0];
        byte[] response = [6, 0, 0, 0];
        Assert.Equal(response, await service.HandleAsync(
            0, "get", Format.Binary, request, CancellationToken.None));
        await Assert.ThrowsAsync<ServiceException>(() => service.HandleAsync(
            0, "find", Format.Binary, request, CancellationToken.None));

        // a type and a call named like the context and its type parameter
        byte[] sum = [5, 0, 0, 0];
        Assert.Equal(sum, await service.HandleAsync(
            2, "context", Format.Binary, request, CancellationToken.None));
    }

    /// <summary>
    /// The renamed service of the tests, which doubles the number, or adds the context to it.
    /// </summary>
    private sealed class TestFinder : IFinder<uint>
    {
        public Task<uint> FindAsync(uint context, uint request, CancellationToken cancellationToken)
        {
            return Task.FromResult(request * 2);
        }

        public Task<TContext> ContextAsync(
            uint context, TContext request, CancellationToken cancellationToken)
        {
            return Task.FromResult(new TContext { Value = request.Value + context });
        }
    }
}
