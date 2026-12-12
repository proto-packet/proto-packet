using System;
using System.Collections.Generic;
using System.Linq;
using ProtoPacket.Bench.Cases.Message;
using ProtoPacket.Bench.Cases.Struct;
using ProtoPacket.Bench.Model;

namespace ProtoPacket.Bench.Cases;

/// <summary>
/// Each case of the benchmarks, by its name.
/// </summary>
/// <remarks>
/// A case is created when it is run, since the data of every case is a lot to make at once.
/// </remarks>
internal static class CaseList
{
    private static readonly (string Name, Func<ICase> Create)[] All =
    [
        ("small (message)", () => new SmallMessage(SmallData.Create())),
        ("small (struct)", () => new SmallStruct(SmallData.Create())),
        ("log, 1 entry (message)", () => new LogMessage(LogData.Create(1))),
        ("log, 1 entry (struct)", () => new LogStruct(LogData.Create(1))),
        ("log, 100 entries (message)", () => new LogMessage(LogData.Create(100))),
        ("log, 100 entries (struct)", () => new LogStruct(LogData.Create(100))),
        ("log, 10,000 entries (message)", () => new LogMessage(LogData.Create(10_000))),
        ("log, 10,000 entries (struct)", () => new LogStruct(LogData.Create(10_000))),
        ("mesh, 100 triangles (message)", () => new MeshMessage(MeshData.Create(100))),
        ("mesh, 100 triangles (struct)", () => new MeshStruct(MeshData.Create(100))),
        ("mesh, 10,000 triangles (message)", () => new MeshMessage(MeshData.Create(10_000))),
        ("mesh, 10,000 triangles (struct)", () => new MeshStruct(MeshData.Create(10_000))),
        ("mesh, 100,000 triangles (message)", () => new MeshMessage(MeshData.Create(100_000))),
        ("mesh, 100,000 triangles (struct)", () => new MeshStruct(MeshData.Create(100_000))),
        ("order, 1 item (message)", () => new OrderMessage(OrderData.Create(1))),
        ("order, 1 item (struct)", () => new OrderStruct(OrderData.Create(1))),
        ("order, 20 items (message)", () => new OrderMessage(OrderData.Create(20))),
        ("order, 20 items (struct)", () => new OrderStruct(OrderData.Create(20))),
        ("order, 1,000 items (message)", () => new OrderMessage(OrderData.Create(1_000))),
        ("order, 1,000 items (struct)", () => new OrderStruct(OrderData.Create(1_000))),
        ("wide, 2 of 32 (message)", () => new WideMessage(WideData.Create(2, false))),
        ("wide, 2 of 32 (struct)", () => new WideStruct(WideData.Create(2, false))),
        ("wide, 8 of 32 (message)", () => new WideMessage(WideData.Create(8, false))),
        ("wide, 8 of 32 (struct)", () => new WideStruct(WideData.Create(8, false))),
        ("wide, 32 of 32 (message)", () => new WideMessage(WideData.Create(32, false))),
        ("wide, 32 of 32 (struct)", () => new WideStruct(WideData.Create(32, false))),
        ("high tags, 2 of 32 (message)", () => new HighTagsMessage(WideData.Create(2, true))),
        ("high tags, 8 of 32 (message)", () => new HighTagsMessage(WideData.Create(8, true))),
        ("high tags, 32 of 32 (message)", () => new HighTagsMessage(WideData.Create(32, true))),
    ];

    /// <summary>
    /// Gets the name of each case, in order.
    /// </summary>
    public static IEnumerable<string> Names => All.Select(entry => entry.Name);

    /// <summary>
    /// Creates the case with the <paramref name="name"/>, and checks it.
    /// </summary>
    /// <exception cref="InvalidOperationException">The case gives a wrong value.</exception>
    public static ICase Create(string name)
    {
        ICase created = All.Single(entry => entry.Name == name).Create();
        if (created.Name != name)
        {
            throw new InvalidOperationException($"{name}: the case is {created.Name}");
        }
        created.Check();
        return created;
    }
}
