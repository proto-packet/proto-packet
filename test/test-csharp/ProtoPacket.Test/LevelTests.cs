using System;
using System.Collections.Generic;
using ProtoPacket.Test.Boxing;
using ProtoPacket.Test.Levels.Messages;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the limit of 64 levels of nested structs, messages and variants.
/// </summary>
public class LevelTests
{
    [Fact]
    public void NestsStructs()
    {
        Assert.Equal(Bytes(Nodes(64)), Node.Decode(Bytes(Nodes(64))).Encode());
        Assert.Equal(Node.FromJson(Json(64)).ToJson(), Json(64));
        AssertTooDeep(() => Nodes(65).Encode());
        AssertTooDeep(() => Nodes(65).ToJson());
        AssertTooDeep(() => Node.Decode(Bytes(Nodes(65))));
        AssertTooDeep(() => Node.FromJson(Json(65)));
    }

    [Fact]
    public void NestsMessages()
    {
        Assert.Equal(Messages(64), Vine.Decode(Messages(64)).Encode());
        AssertTooDeep(() => Vine.Decode(Messages(65)));
    }

    [Fact]
    public void NestsVariants()
    {
        Assert.Equal(Expressions(64), Expression.Decode(Expressions(64)).Encode());
        AssertTooDeep(() => Expression.Decode(Expressions(65)));
        Expression value = new Expression.Number(0);
        for (int index = 1; index < 65; index++)
        {
            value = new Expression.Negate(value);
        }
        AssertTooDeep(() => value.Encode());
    }

    private static void AssertTooDeep(Action action)
    {
        Assert.Equal(PacketError.NestedTooDeep, Assert.Throws<PacketException>(action).Reason);
    }

    /// <summary>
    /// Creates <paramref name="count"/> nodes, each holding the next.
    /// </summary>
    private static Node Nodes(int count)
    {
        Node node = new Node { Value = 0 };
        for (int index = 1; index < count; index++)
        {
            node = new Node { Value = 0, Next = node };
        }
        return node;
    }

    /// <summary>
    /// Gets the bytes of the nodes: <c>[value][bits: next][next]</c>.
    /// </summary>
    private static byte[] Bytes(Node node)
    {
        List<byte> bytes = [];
        for (Node? next = node; next is not null; next = next.Next)
        {
            bytes.AddRange([0, 0, 0, 0, next.Next is null ? (byte)0 : (byte)1]);
        }
        return [.. bytes];
    }

    /// <summary>
    /// Gets the JSON of <paramref name="count"/> nodes, each holding the next.
    /// </summary>
    private static string Json(int count)
    {
        string json = "{\"value\":0}";
        for (int index = 1; index < count; index++)
        {
            json = $"{{\"value\":0,\"next\":{json}}}";
        }
        return json;
    }

    /// <summary>
    /// Gets the bytes of <paramref name="count"/> messages, each holding the next as its field 5.
    /// </summary>
    private static byte[] Messages(int count)
    {
        byte[] bytes = [];
        for (int index = 1; index < count; index++)
        {
            bytes = [0, 0, 0x10, 0, 0, 0, 0, 0, 0, 0, .. bytes];
        }
        return bytes;
    }

    /// <summary>
    /// Gets the bytes of <paramref name="count"/> expressions, each negating the next.
    /// </summary>
    private static byte[] Expressions(int count)
    {
        byte[] bytes = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        for (int index = 1; index < count; index++)
        {
            bytes = [2, 0, .. bytes];
        }
        return bytes;
    }
}
