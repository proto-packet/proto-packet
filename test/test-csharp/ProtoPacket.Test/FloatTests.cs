using System;
using System.Collections.Generic;
using System.Linq;
using ProtoPacket.Codecs;
using ProtoPacket.Test.Numbers.Floats;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the <c>f16</c> and <c>f128</c> types: conversions, text, validation, order and JSON.
/// </summary>
public class FloatTests
{
    private static readonly UInt128 QuadMax = new UInt128(0x7FFE_FFFF_FFFF_FFFF, ulong.MaxValue);
    private static readonly UInt128 QuadOne = new UInt128(0x3FFF_0000_0000_0000, 0);
    private static readonly UInt128 Sign = UInt128.One << 127;

    [Fact]
    public void ConvertsHalves()
    {
        // the nearest `f16`, with ties to even
        (double Value, ushort Bits)[] cases =
        [
            (1.0, 0x3C00),
            (-2.0, 0xC000),
            (0.1, 0x2E66),
            (65504.0, 0x7BFF),
            (65519.99, 0x7BFF),
            (65520.0, 0x7C00),
            (1e10, 0x7C00),
            (-1e10, 0xFC00),
            (Math.Pow(2, -24), 0x0001),
            (Math.Pow(2, -25), 0x0000),
            (Math.Pow(2, -25) * 1.000001, 0x0001),
            (3 * Math.Pow(2, -25), 0x0002),
            (Math.Pow(2, -14), 0x0400),
            (Math.Pow(2, -14) - Math.Pow(2, -24), 0x03FF),
            (1 + Math.Pow(2, -11), 0x3C00),
            (1 + (3 * Math.Pow(2, -11)), 0x3C02),
            (-0.0, 0x0000),
            (double.NaN, 0x7E00),
            (double.PositiveInfinity, 0x7C00),
            (double.NegativeInfinity, 0xFC00),
            (1e-300, 0x0000),
        ];
        foreach ((double value, ushort bits) in cases)
        {
            Assert.True(bits == Stored((Half)value), $"{value}");
        }

        // an `f16` is exact as an `f32` and an `f64`, and so is its shortest `f64`
        for (int bits = 0; bits <= ushort.MaxValue; bits++)
        {
            if (TryHalf((ushort)bits, out Half value))
            {
                Assert.True(bits == Stored((Half)(double)value), $"{bits:X4}");
                Assert.True(bits == Stored((Half)(float)value), $"{bits:X4}");
                Assert.True(bits == Stored((Half)F16Codec.ToShortestDouble(value)), $"{bits:X4}");
            }
        }

        // the shortest `f64` is the value of the shortest decimal
        (ushort Bits, double Value)[] shortest =
        [
            (0x2E66, 0.1),
            (0x7BFF, 65500),
            (0x3C01, 1.001),
            (0x0001, 6e-8),
            (0x03FF, 0.000061),
        ];
        foreach ((ushort bits, double value) in shortest)
        {
            Assert.Equal(value, F16Codec.ToShortestDouble(HalfOf(bits)));
        }
    }

    [Fact]
    public void ValidatesAndOrdersHalves()
    {
        // `-0.0` and any NaN but the one NaN aren't values
        (ushort Bits, bool IsValid)[] cases =
        [
            (0x0000, true),
            (0x8000, false),
            (0x7C00, true),
            (0x7E00, true),
            (0x7E01, false),
            (0x7C01, false),
            (0xFE00, false),
            (0x8001, true),
        ];
        foreach ((ushort bits, bool isValid) in cases)
        {
            Assert.True(isValid == TryHalf(bits, out _), $"{bits:X4}");
        }
        Assert.Equal(0, Stored(HalfOf(0x8000)));
        Assert.Equal(0x7E00, Stored(HalfOf(0xFE01)));

        // an `f16` is ordered by number, with the NaN last
        Half[] ordered =
        [
            Half.NegativeInfinity,
            HalfOf(0xBC00),
            HalfOf(0x8001),
            HalfOf(0x0000),
            HalfOf(0x0001),
            Half.PositiveInfinity,
            Half.NaN,
        ];
        for (int index = 1; index < ordered.Length; index++)
        {
            Assert.True(F16Codec.Compare(ordered[index - 1], ordered[index]) < 0, $"{index}");
        }
    }

    [Fact]
    public void ConvertsQuads()
    {
        // a `double` is exact as an `f128`
        (double Value, UInt128 Bits)[] cases =
        [
            (1.0, QuadOne),
            (-1.0, QuadOne | Sign),
            (0.5, (UInt128)0x3FFE << 112),
            (-0.0, 0),
            (double.NaN, Float128.NaNBits),
            (double.PositiveInfinity, (UInt128)0x7FFF << 112),
            (double.Epsilon, (UInt128)(16383 - 1074) << 112),
            (double.MaxValue, ((UInt128)0x43FE << 112) | ((UInt128.One << 112) - (UInt128.One << 60))),
        ];
        foreach ((double value, UInt128 bits) in cases)
        {
            Float128 quad = value;
            Assert.True(bits == quad.Bits, $"{value}");
            Assert.Equal(value, (double)quad);
        }

        // the nearest `double` to an `f128`, with ties to even
        UInt128 tie = QuadOne | (UInt128.One << 59);
        UInt128 low = (UInt128)(16383 - 1075) << 112;
        (UInt128 Bits, double Value)[] nearest =
        [
            (tie, 1.0),
            (tie | 1, Math.BitIncrement(1.0)),
            (tie | (UInt128.One << 60), Math.BitIncrement(Math.BitIncrement(1.0))),
            (QuadMax, double.PositiveInfinity),
            (1, 0.0),
            (low, 0.0),
            (low | 1, double.Epsilon),
            (((UInt128)0x43FE << 112) | ((UInt128.One << 112) - (UInt128.One << 59)), double.PositiveInfinity),
        ];
        foreach ((UInt128 bits, double value) in nearest)
        {
            Assert.Equal(value, Float128.FromBits(bits).ToDouble());
        }
    }

    [Fact]
    public void WritesAndParsesQuads()
    {
        // the text of an `f128` is its shortest decimal, laid out like an `f64` in JSON
        (UInt128 Bits, string Text)[] cases =
        [
            (0, "0.0"),
            (QuadOne, "1.0"),
            (QuadOne | Sign, "-1.0"),
            (new UInt128(0x3FFB_9999_9999_9999, 0x9999_9999_9999_999A), "0.1"),
            ((UInt128)0x3FFE << 112, "0.5"),
            (Float128.NaNBits, "NaN"),
            ((UInt128)0x7FFF << 112, "Infinity"),
            ((UInt128)0xFFFF << 112, "-Infinity"),
        ];
        foreach ((UInt128 bits, string text) in cases)
        {
            Assert.Equal(text, Float128.FromBits(bits).ToString());
            Assert.Equal(Float128.FromBits(bits), Float128.Parse(text));
        }
        (string Text, string Expected)[] texts =
        [
            ("1e15", "1000000000000000.0"),
            ("1e16", "1e+16"),
            ("12345.678", "12345.678"),
            ("0.00001", "0.00001"),
            ("0.000001", "1e-6"),
            ("-1.5e-300", "-1.5e-300"),
            ("1.189731495357231765085759326628007e4932", "1.189731495357231765085759326628007e+4932"),
            ("6.475175119438025110924438958227647e-4966", "6e-4966"),
            ("1e5000", "Infinity"),
            ("-1e5000", "-Infinity"),
            ("1e-5000", "0.0"),
            ("-0", "0.0"),
            ("0012.50", "12.5"),
            ("3.3e-4966", "6e-4966"),
            ("3.2e-4966", "0.0"),
        ];
        foreach ((string text, string expected) in texts)
        {
            Assert.Equal(expected, Float128.Parse(text).ToString());
        }
        Assert.True(QuadMax == Float128.Parse("1.189731495357231765085759326628007e4932").Bits);
        Assert.True(UInt128.One == Float128.Parse("6e-4966").Bits);

        // every edge, and the `f128` of each `double` read back from its text
        foreach (Float128 value in QuadEdges())
        {
            Assert.Equal(value, Float128.Parse(value.ToString()));
        }
        double[] doubles = [0.1, 1.0 / 3, 2.0 / 3, 1e-310, 123456789.0, double.MaxValue, 2.2250738585072014e-308];
        foreach (double value in doubles)
        {
            Float128 quad = value;
            Assert.Equal(quad, Float128.Parse(quad.ToString()));
        }

        // text that isn't a number is rejected
        string[] invalid = ["", "-", "1.", ".5", "1e", "1e+", "+1", " 1", "1 ", "0x1", "inf", "nan", "1,5"];
        foreach (string text in invalid)
        {
            Assert.False(Float128.TryParse(text, out _), text);
        }
    }

    [Fact]
    public void ValidatesAndOrdersQuads()
    {
        // `-0.0` and any NaN but the one NaN aren't values
        (UInt128 Bits, bool IsValid)[] cases =
        [
            (0, true),
            (Sign, false),
            (Float128.NaNBits, true),
            (Float128.NaNBits | 1, false),
            (Float128.NaNBits | Sign, false),
            (((UInt128)0x7FFF << 112) | 1, false),
        ];
        foreach ((UInt128 bits, bool isValid) in cases)
        {
            Assert.Equal(isValid, Float128.IsValidBits(bits));
        }
        Assert.Equal(Float128.FromBits(0), Float128.FromBitsNormalized(Sign));
        Assert.Equal(Float128.NaN, Float128.FromBitsNormalized(Float128.NaNBits | 1));

        // an `f128` is ordered by number, with the NaN last
        Float128[] ordered =
        [
            Float128.NegativeInfinity,
            Float128.FromBits(QuadOne | Sign),
            Float128.FromBits(0),
            Float128.FromBits(1),
            Float128.PositiveInfinity,
            Float128.NaN,
        ];
        for (int index = 1; index < ordered.Length; index++)
        {
            Assert.True(ordered[index - 1] < ordered[index], $"{index}");
        }
    }

    [Fact]
    public void RejectsInvalidFloatsInFields()
    {
        // `-0.0` in each float field of a struct, and in a message field
        FloatFields value = Fields();
        value.Three = HalfOf(0x3C00);
        value.Six = [Float128.FromBits(QuadOne), Float128.FromBits(QuadOne)];
        byte[] bytes = value.Encode();
        foreach ((int offset, int size) in new[] { (0, 2), (2, 16), (18, 2), (36, 16) })
        {
            byte[] invalid = [.. bytes];
            invalid.AsSpan(offset, size - 1).Clear();
            invalid[offset + size - 1] = 0x80;
            Assert.Equal(PacketError.InvalidFloat, Assert.Throws<PacketException>(
                () => FloatFieldsRef.Create(invalid)).Reason);
            Assert.Equal(PacketError.InvalidFloat, Assert.Throws<PacketException>(
                () => FloatFields.Decode(invalid)).Reason);
        }
        byte[] message = new FloatMessage { Two = Float128.FromBits(QuadOne) }.Encode();
        message.AsSpan(message.Length - 16).Clear();
        message[^1] = 0x80;
        Assert.Equal(PacketError.InvalidFloat, Assert.Throws<PacketException>(
            () => FloatMessageRef.Create(message)).Reason);
    }

    [Fact]
    public void WritesAndReadsJson()
    {
        // an `f16` is the number of its shortest decimal, and an `f128` is the text of it
        FloatMessage message = new FloatMessage
        {
            One = HalfOf(0x2E66),
            Two = Float128.Parse("0.1"),
            Three = [Float128.NaN, Float128.NegativeInfinity, Float128.FromBits(QuadMax)],
        };
        string json = "{\"one\":0.1,\"two\":\"0.1\",\"three\":[\"NaN\",\"-Infinity\","
            + "\"1.189731495357231765085759326628007e+4932\"]}";
        Assert.Equal(json, message.ToJson());
        Assert.Equal(message, FloatMessage.FromJson(json));
        (ushort Bits, string Json)[] halves =
        [
            (0x7BFF, "65500.0"),
            (0x0001, "6e-8"),
            (0x7E00, "\"NaN\""),
            (0xFC00, "\"-Infinity\""),
        ];
        foreach ((ushort bits, string text) in halves)
        {
            Assert.Equal(text, Packet.ToJson<Half, F16Codec>(HalfOf(bits)));
            Assert.Equal(bits, Stored(Packet.FromJson<Half, F16Codec>(text)));
        }

        // a number is read as the nearest `f16`, and one past the largest is rejected
        Assert.Equal(0x2E66, Stored(Packet.FromJson<Half, F16Codec>("0.1000001")));
        Assert.Equal(0x7BFF, Stored(Packet.FromJson<Half, F16Codec>("65519")));
        Assert.Throws<PacketException>(() => Packet.FromJson<Half, F16Codec>("65520"));
        Assert.Throws<PacketException>(() => Packet.FromJson<Half, F16Codec>("1e300"));

        // an `f128` is never a number, which would lose its precision
        Assert.Throws<PacketException>(() => Packet.FromJson<Float128, F128Codec>("0.1"));
        Assert.Throws<PacketException>(() => Packet.FromJson<Float128, F128Codec>("\"0.1x\""));

        // a map of `f128` keys is a list of entries, since a float isn't a text key
        FloatFields value = Fields();
        value.Seven.Add(HalfOf(0x3C00));
        value.Eight.Add(Float128.FromBits(QuadOne), HalfOf(0x3C00));
        Assert.Contains("\"eight\":[[\"1.0\",1.0]]", value.ToJson(), StringComparison.Ordinal);
        Assert.Equal(value, FloatFields.FromJson(value.ToJson()));
    }

    [Fact]
    public void OrdersSetsAndMapsByNumber()
    {
        // a set and the keys of a map are in the order of the codec, with the NaN last
        FloatFields value = Fields();
        foreach (Half half in new[] { Half.NaN, HalfOf(0x3C00), Half.NegativeInfinity, HalfOf(0xBC00) })
        {
            value.Seven.Add(half);
        }
        foreach (Float128 quad in QuadEdges())
        {
            value.Eight.Add(quad, HalfOf(0x3C00));
        }
        FloatFields decoded = FloatFields.Decode(value.Encode());
        Assert.Equal([0xFC00, 0xBC00, 0x3C00, 0x7E00], decoded.Seven.Select(Stored));
        Assert.Equal(QuadEdges().Order(), decoded.Eight.Keys);
        Assert.Equal(value, decoded);
    }

    /// <summary>
    /// Gets the <c>f16</c> of the <paramref name="bits"/>.
    /// </summary>
    private static Half HalfOf(ushort bits)
    {
        return BitConverter.UInt16BitsToHalf(bits);
    }

    /// <summary>
    /// Gets the <c>f16</c> of the <paramref name="bits"/>, if they are a value.
    /// </summary>
    private static bool TryHalf(ushort bits, out Half value)
    {
        try
        {
            value = F16Codec.Read(BitConverter.GetBytes(bits), 0);
            return true;
        }
        catch (PacketException)
        {
            value = default;
            return false;
        }
    }

    /// <summary>
    /// Gets the bits an <c>f16</c> is stored as.
    /// </summary>
    private static ushort Stored(Half value)
    {
        return BitConverter.ToUInt16(Packet.Encode<Half, F16Codec>(value));
    }

    /// <summary>
    /// Gets the <c>f128</c> values at the edges: NaN, the infinities, the largest, a subnormal and 0.
    /// </summary>
    private static Float128[] QuadEdges()
    {
        return
        [
            Float128.NaN,
            Float128.PositiveInfinity,
            Float128.NegativeInfinity,
            Float128.FromBits(QuadMax),
            Float128.FromBits(1),
            Float128.FromBits((UInt128.One << 112) - 1),
            Float128.FromBits(0),
            Float128.FromBits(QuadOne | Sign),
        ];
    }

    /// <summary>
    /// Creates the fields with every float 0 and every collection empty.
    /// </summary>
    private static FloatFields Fields()
    {
        return new FloatFields
        {
            One = default,
            Two = default,
            Five = [],
            Six = [default, default],
            Seven = SetCodec<Half, F16Codec>.Create(),
            Eight = MapCodec<Float128, Half, F128Codec, F16Codec>.Create(),
            Nine = [],
            Ten = [],
        };
    }
}
