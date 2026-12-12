using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Numerics;
using ProtoPacket.Codecs;
using ProtoPacket.Test.Numbers.BigInts;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the <c>bigint</c> type: encodings, validation, text, order and JSON.
/// </summary>
public class BigIntTests
{
    [Fact]
    public void Encoding()
    {
        // a `bigint` is its fewest little-endian two's complement bytes, and 0 has none
        (BigInteger Value, byte[] Bytes)[] cases =
        [
            (0, []),
            (1, [0x01]),
            (-1, [0xFF]),
            (127, [0x7F]),
            (128, [0x80, 0x00]),
            (-128, [0x80]),
            (-129, [0x7F, 0xFF]),
            (255, [0xFF, 0x00]),
            (256, [0x00, 0x01]),
            (-256, [0x00, 0xFF]),
            (long.MinValue, [0, 0, 0, 0, 0, 0, 0, 0x80]),
            (ulong.MaxValue, [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00]),
        ];
        foreach ((BigInteger value, byte[] bytes) in cases)
        {
            Assert.Equal(bytes, Packet.Encode<BigInteger, BigIntCodec>(value));
            Assert.Equal(value, Packet.Decode<BigInteger, BigIntCodec>(bytes));
        }

        // more bytes than the fewest are rejected
        byte[][] invalid =
        [
            [0x00],
            [0x7F, 0x00],
            [0xFF, 0xFF],
            [0x80, 0xFF],
            [0x01, 0x00, 0x00],
            [0x00, 0x00],
        ];
        foreach (byte[] bytes in invalid)
        {
            AssertInvalid(() => Packet.Decode<BigInteger, BigIntCodec>(bytes));
        }
    }

    [Fact]
    public void Text()
    {
        // the decimal text
        (string Text, string Expected)[] cases =
        [
            ("0", "0"),
            ("-0", "0"),
            ("007", "7"),
            ("-129", "-129"),
            ("340282366920938463463374607431768211455", "340282366920938463463374607431768211455"),
            ("-170141183460469231731687303715884105728", "-170141183460469231731687303715884105728"),
            ("1000000000000000000000000000000000000000000000", "1000000000000000000000000000000000000000000000"),
        ];
        foreach ((string text, string expected) in cases)
        {
            BigInteger value = Packet.FromJson<BigInteger, BigIntCodec>($"\"{text}\"");
            Assert.Equal($"\"{expected}\"", Packet.ToJson<BigInteger, BigIntCodec>(value));
        }
        foreach (string text in new[] { "", "-", "+1", "1.0", " 1", "1e3", "--1", "0x10" })
        {
            Assert.Throws<PacketException>(() => Packet.FromJson<BigInteger, BigIntCodec>($"\"{text}\""));
        }

        // it is ordered by number
        string[] ordered =
        [
            "-1000000000000000000000000000000",
            "-129",
            "-128",
            "-1",
            "0",
            "1",
            "127",
            "128",
            "255",
            "256",
            "1000000000000000000000000000000",
        ];
        for (int index = 1; index < ordered.Length; index++)
        {
            Assert.True(BigIntCodec.Compare(Parse(ordered[index - 1]), Parse(ordered[index])) < 0);
        }
    }

    [Fact]
    public void Encodings()
    {
        // a `bigint` case is its bytes after the tag
        Assert.Equal([1, 0, 0x7F, 0xFF], new BigIntCase.Value_(-129).Encode());

        // a set and the keys of a map are ordered by number
        BigIntFields value = new BigIntFields
        {
            One = -129,
            Three = [],
            Four = [128, -1],
            Five = SetCodec<BigInteger, BigIntCodec>.Create(),
            Six = MapCodec<BigInteger, BigInteger, BigIntCodec, BigIntCodec>.Create(),
        };
        foreach (BigInteger edge in Edges())
        {
            value.Three.Add(edge);
            value.Five.Add(edge);
            value.Six.Add(edge, -edge);
        }
        BigIntFields decoded = BigIntFields.Decode(value.Encode());
        Assert.Equal(value, decoded);
        Assert.Equal(Edges().Order(), decoded.Five);
        Assert.Equal(Edges().Order(), decoded.Six.Keys);
    }

    [Fact]
    public void Validation()
    {
        // more bytes than the fewest are rejected wherever they are
        AssertInvalid(() => BigIntCaseRef.Create(new byte[] { 1, 0, 0x00 }));
        AssertInvalid(() => BigIntCaseRef.Create(new byte[] { 1, 0, 0x7F, 0x00 }));
        AssertInvalid(() => BigIntCase.Decode([1, 0, 0xFF, 0xFF]));
        byte[] list = Packet.Encode<List<BigInteger>, ListCodec<BigInteger, BigIntCodec>>([1, 2]);
        list[^1] = 0;
        AssertInvalid(() => Packet.Decode<List<BigInteger>, ListCodec<BigInteger, BigIntCodec>>(list));

        // a message field
        byte[] message = new BigIntMessage { One = 1 }.Encode();
        message[^1] = 0;
        AssertInvalid(() => BigIntMessageRef.Create(message));
        AssertInvalid(() => BigIntMessage.Decode(message));
    }

    [Fact]
    public void Json()
    {
        // a `bigint` is its decimal text, and it is a text key
        BigIntMessage message = new BigIntMessage
        {
            One = -129,
            Two = [0, UInt128.MaxValue],
            Three = new SortedDictionary<BigInteger, string> { [7] = "seven" },
        };
        string json = "{\"one\":\"-129\",\"two\":[\"0\",\"340282366920938463463374607431768211455\"],\"three\":{\"7\":\"seven\"}}";
        Assert.Equal(json, message.ToJson());
        Assert.Equal(message, BigIntMessage.FromJson(json));

        // an integer number is read too
        Assert.Equal(-5, Packet.FromJson<BigInteger, BigIntCodec>("-5"));
        foreach (string text in new[] { "\"1.5\"", "\"\"", "1.5", "\"+1\"" })
        {
            Assert.Throws<PacketException>(() => Packet.FromJson<BigInteger, BigIntCodec>(text));
        }
    }

    /// <summary>
    /// Gets the integers at the edges of their bytes, and a large one.
    /// </summary>
    private static BigInteger[] Edges()
    {
        return
        [
            0,
            -1,
            127,
            128,
            -128,
            -129,
            UInt128.MaxValue,
            Int128.MinValue,
            Parse("-123456789012345678901234567890123456789012345678901234567890"),
        ];
    }

    /// <summary>
    /// Parses the decimal <paramref name="text"/>.
    /// </summary>
    private static BigInteger Parse(string text)
    {
        return BigInteger.Parse(text, CultureInfo.InvariantCulture);
    }

    /// <summary>
    /// Asserts that the <paramref name="action"/> fails with <see cref="PacketError.InvalidBigInt"/>.
    /// </summary>
    private static void AssertInvalid(Func<object> action)
    {
        Assert.Equal(PacketError.InvalidBigInt, Assert.Throws<PacketException>(action).Reason);
    }
}
