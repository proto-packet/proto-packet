using System;
using ProtoPacket.Codecs;
using ProtoPacket.Test.Numbers.Probabilities;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the <c>p8</c>, <c>p16</c> and <c>p32</c> types: conversions, encodings and JSON.
/// </summary>
public class ProbabilityTests
{
    [Fact]
    public void Probabilities()
    {
        // a probability is `n / MAX`, so 0 and 1 are exact
        Assert.Equal(0.0, Probability8.Zero.ToDouble());
        Assert.Equal(1.0, Probability8.One.ToDouble());
        Assert.Equal(uint.MaxValue, Probability32.One.Bits);
        Assert.Equal(0.2, new Probability8(51).ToDouble());
        Assert.Equal(32768.0 / 65535.0, new Probability16(32768).ToDouble());

        // the nearest probability, clamped to 0 and 1
        (double Value, byte Bits)[] cases =
        [
            (0.0, 0),
            (1.0, 255),
            (0.5, 128),
            (0.2, 51),
            (0.001, 0),
            (0.002, 1),
            (-0.5, 0),
            (1.5, 255),
            (double.NaN, 0),
            (double.PositiveInfinity, 255),
            (double.NegativeInfinity, 0),
        ];
        foreach ((double value, byte bits) in cases)
        {
            Assert.True(bits == Probability8.FromDouble(value).Bits, $"{value}");
        }

        // every probability is read back from its `double`
        for (int bits = 0; bits <= ushort.MaxValue; bits++)
        {
            Probability16 value = new((ushort)bits);
            Assert.Equal(value, Probability16.FromDouble(value.ToDouble()));
        }
        foreach (uint bits in new uint[] { 0, 1, 2, uint.MaxValue / 2, (uint.MaxValue / 2) + 1, uint.MaxValue - 1, uint.MaxValue })
        {
            Probability32 value = new(bits);
            Assert.Equal(value, Probability32.FromDouble(value.ToDouble()));
        }

        // it is ordered by its bits
        Assert.True(new Probability8(1) < new Probability8(2));
        Assert.True(P8Codec.Compare(new Probability8(1), new Probability8(2)) < 0);
    }

    [Fact]
    public void Encodings()
    {
        // a probability is its little-endian bits, and every bit pattern is a probability
        Assert.Equal([2, 0, 4, 3, 2, 1], new ProbabilityCase.ThirtyTwo(new Probability32(0x0102_0304)).Encode());
        for (int bits = 0; bits <= byte.MaxValue; bits++)
        {
            Assert.Equal((byte)bits, Packet.Decode<Probability8, P8Codec>([(byte)bits]).Bits);
        }
        Assert.Equal(ushort.MaxValue, Packet.Decode<Probability16, P16Codec>([0xFF, 0xFF]).Bits);
    }

    [Fact]
    public void Json()
    {
        // a probability is its number, which is read back as the same probability
        ProbabilityMessage message = new ProbabilityMessage { One = new Probability8(51), Two = Probability32.One };
        Assert.Equal("{\"one\":0.2,\"two\":1.0}", message.ToJson());
        Assert.Equal(message, ProbabilityMessage.FromJson(message.ToJson()));
        Assert.Equal("0.3333333333333333", Packet.ToJson<Probability32, P32Codec>(new Probability32(uint.MaxValue / 3)));

        // a number from 0 to 1 is read as the nearest probability
        Assert.Equal(Probability8.One, Packet.FromJson<Probability8, P8Codec>("1"));
        Assert.Equal(new Probability8(128), Packet.FromJson<Probability8, P8Codec>("0.5"));
        foreach (string json in new[] { "-0.1", "1.01", "2", "-1", "\"0.5\"" })
        {
            Assert.Throws<PacketException>(() => Packet.FromJson<Probability8, P8Codec>(json));
        }
    }
}
