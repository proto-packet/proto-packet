using System;
using System.Collections.Generic;
using ProtoPacket.Codecs;
using ProtoPacket.Test.Structs.Keys;
using ProtoPacket.Test.Structs.Maps;
using ProtoPacket.Test.Structs.Sets;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the order of the elements of sets and the keys of maps, which is the order of their codec.
/// </summary>
public class OrderTests
{
    [Fact]
    public void WritesSetsInTheOrderOfTheirCodec()
    {
        SetFields value = Sets();
        value.Two = new SortedSet<string>(StringComparer.Ordinal) { "b", "B", "a" };
        value.Four = SetCodec<byte[], BytesCodec>.Create();
        value.Four.UnionWith([[1, 0], [], [1]]);
        string json = value.ToJson();
        Assert.Contains("\"two\":[\"B\",\"a\",\"b\"]", json);
        Assert.Contains("\"four\":[\"\",\"AQ==\",\"AQA=\"]", json);
        SetFields decoded = SetFields.Decode(value.Encode());
        Assert.Equal(value, decoded);
        Assert.Equal(json, decoded.ToJson());
    }

    [Fact]
    public void RejectsSetsThatAreNotIncreasing()
    {
        Assert.Equal(PacketError.InvalidSet, Assert.Throws<PacketException>(
            () => SetCodec<uint, U32Codec>.Read([2, 0, 0, 0, 1, 0, 0, 0], 64)).Reason);
        Assert.Equal(PacketError.InvalidSet, Assert.Throws<PacketException>(
            () => SetCodec<uint, U32Codec>.Read([1, 0, 0, 0, 1, 0, 0, 0], 64)).Reason);
        Assert.Throws<PacketException>(
            () => Packet.FromJson<SortedSet<uint>, SetCodec<uint, U32Codec>>("[1,1]"));
    }

    [Fact]
    public void WritesMapsInTheOrderOfTheirCodec()
    {
        KeyOrder value = Keys();
        IComparer<int> descending = Comparer<int>.Create((x, y) => y.CompareTo(x));
        value.Signed = new SortedDictionary<int, byte>(descending)
        {
            [-1] = 1,
            [1] = 2,
        };
        value.Floats = new SortedDictionary<float, byte> { [float.NaN] = 1, [-1] = 2, [0] = 3 };
        value.Lists = MapCodec<byte[], byte, BytesCodec, U8Codec>.Create();
        value.Lists[[1]] = 1;
        value.Lists[[]] = 2;
        string json = value.ToJson();
        Assert.Contains("\"signed\":{\"-1\":1,\"1\":2}", json);
        Assert.Contains("\"floats\":[[-1.0,2],[0.0,3],[\"NaN\",1]]", json);
        Assert.Contains("\"lists\":[[\"\",2],[\"AQ==\",1]]", json);
        KeyOrder decoded = KeyOrder.Decode(value.Encode());
        Assert.Equal(value, decoded);
        Assert.Equal(json, decoded.ToJson());
    }

    [Fact]
    public void RejectsRepeatedMapKeys()
    {
        Assert.Throws<PacketException>(() => MapFields.FromJson(
            "{\"one\":{\"1\":1,\"1\":2},\"two\":{},\"three\":[],\"four\":[],\"five\":{},"
                + "\"seven\":{}}"));
    }

    /// <summary>
    /// Creates the set fields, each empty.
    /// </summary>
    private static SetFields Sets()
    {
        return new SetFields
        {
            One = [],
            Two = [],
            Three = [],
            Four = SetCodec<byte[], BytesCodec>.Create(),
            Five = SetCodec<SortedSet<byte>, SetCodec<byte, U8Codec>>.Create(),
            Seven = [],
            Eight = [],
        };
    }

    /// <summary>
    /// Creates the key order, with each map empty.
    /// </summary>
    private static KeyOrder Keys()
    {
        return new KeyOrder
        {
            Signed = [],
            Chars = [],
            Floats = [],
            Dates = [],
            Ids = [],
            Lists = MapCodec<byte[], byte, BytesCodec, U8Codec>.Create(),
            Arrays = MapCodec<ushort[], byte, ArrayCodec<ushort, U16Codec, Digit2>, U8Codec>
                .Create(),
            Maps = MapCodec<
                SortedDictionary<byte, byte>,
                byte,
                MapCodec<byte, byte, U8Codec, U8Codec>,
                U8Codec>.Create(),
            Pairs = [],
            Labeled = [],
        };
    }
}
