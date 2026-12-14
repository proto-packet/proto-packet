using System;
using System.Collections.Generic;
using ProtoPacket.Codecs;
using ProtoPacket.Test.Structs.Maps;
using ProtoPacket.Test.Structs.Nested;
using ProtoPacket.Test.Structs.Types;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests mutable view read access via <c>AsView</c> and key lookups on map views.
/// </summary>
public class ViewTests
{
    /// <summary>
    /// Checks that <c>AsView()</c> reads native structs, mutable refs, and buffers.
    /// </summary>
    [Fact]
    public void ViewMutAsViewReflectsMutations()
    {
        StructFields native = new()
        {
            One = new Point { X = 1, Y = 2 },
            Two = null,
            Three = new SpecialTypes { One = Guid.Empty, Two = "tail" },
            Four = null,
        };
        byte[] bytes = native.Encode();
        StructFieldsMut mut = StructFieldsMut.Create(bytes);
        StructFieldsBuf buf = StructFieldsBuf.From(native);

        CheckViewMutAsView(native);
        CheckViewMutAsView(mut);
        CheckViewMutAsView(buf);
    }

    private static void CheckViewMutAsView<T>(T viewMut)
        where T : IStructFieldsViewMut
    {
        IStructFieldsView before = viewMut.AsView();
        Assert.Equal(1u, before.One.X);
        Assert.Equal(2u, before.One.Y);
        Assert.Null(before.Two);
        Assert.Equal("tail", before.Three.Two);

        viewMut.SetOne(new Point { X = 9, Y = 10 });
        viewMut.SetTwo(new Point { X = 11, Y = 12 });

        IStructFieldsView after = viewMut.AsView();
        Assert.Equal(9u, after.One.X);
        Assert.Equal(10u, after.One.Y);
        Assert.NotNull(after.Two);
        Assert.Equal(11u, after.Two.X);
        Assert.Equal(12u, after.Two.Y);
        Assert.Equal("tail", after.Three.Two);
    }

    /// <summary>
    /// Checks key lookups on map views across native values, refs, and buffers.
    /// </summary>
    [Fact]
    public void MapViewSupportsKeyLookups()
    {
        SortedDictionary<uint, ulong> one = new() { [1u] = 10ul, [2u] = 20ul };
        SortedDictionary<string, string> two = new(StringComparer.Ordinal)
        {
            ["alpha"] = "first",
            ["beta"] = "second",
        };
        SortedDictionary<Point, SpecialTypes> three =
            MapCodec<Point, SpecialTypes, PointCodec, SpecialTypesCodec>.Create();
        Point p1 = new() { X = 1, Y = 2 };
        Point pMissing = new() { X = 9, Y = 9 };
        three[p1] = new SpecialTypes { One = Guid.Empty, Two = "found" };

        SortedDictionary<byte[], List<string>> four =
            MapCodec<byte[], List<string>, BytesCodec, ListCodec<string, StringCodec>>.Create();
        four[[1, 2]] = ["a", "b"];

        SortedDictionary<byte, SortedDictionary<byte, bool>> five = new()
        {
            [1] = new SortedDictionary<byte, bool> { [2] = true },
        };

        MapFields native = new()
        {
            One = one,
            Two = two,
            Three = three,
            Four = four,
            Five = five,
            Six = null,
            Seven = [],
        };

        byte[] bytes = native.Encode();
        MapFieldsRef reference = MapFieldsRef.Create(bytes);
        MapFieldsBuf buf = MapFieldsBuf.From(native);

        foreach (IMapFieldsView view in new IMapFieldsView[] { native, reference, buf })
        {
            Assert.Equal(2, view.One.Count);
            Assert.True(view.One.ContainsKey(1u));
            Assert.False(view.One.ContainsKey(3u));
            Assert.Equal(20ul, view.One[2u]);
            Assert.True(view.One.TryGetValue(1u, out ulong v1));
            Assert.Equal(10ul, v1);
            Assert.False(view.One.TryGetValue(3u, out _));
            Assert.Throws<KeyNotFoundException>(() => _ = view.One[3u]);

            Assert.True(view.Two.ContainsKey("alpha"));
            Assert.False(view.Two.ContainsKey("gamma"));
            Assert.Equal("second", view.Two["beta"]);
            Assert.True(view.Two.TryGetValue("alpha", out string? text));
            Assert.Equal("first", text);
            Assert.False(view.Two.TryGetValue("gamma", out _));

            Assert.True(view.Three.ContainsKey(p1));
            Assert.False(view.Three.ContainsKey(pMissing));
            Assert.Equal("found", view.Three[p1].Two);
            Assert.True(view.Three.TryGetValue(p1, out ISpecialTypesView? special));
            Assert.Equal("found", special.Two);
            Assert.False(view.Three.TryGetValue(pMissing, out _));
            Assert.Throws<KeyNotFoundException>(() => _ = view.Three[pMissing]);

            Assert.True(view.Four.ContainsKey([1, 2]));
            Assert.False(view.Four.ContainsKey([3]));
            Assert.True(view.Four.TryGetValue([1, 2], out IReadOnlyList<string>? strings));
            Assert.Equal(["a", "b"], strings);

            Assert.True(view.Five.TryGetValue(1, out IMapView<byte, byte, bool>? inner));
            Assert.True(inner.ContainsKey(2));
            Assert.True(inner[2]);
            Assert.False(inner.ContainsKey(9));
        }
    }
}
