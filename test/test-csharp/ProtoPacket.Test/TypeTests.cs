using System;
using ProtoPacket.Test.Structs.Bitsets;
using ProtoPacket.Test.Structs.Fields;
using ProtoPacket.Test.TimeOfDay;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the types of the runtime: bitsets, times, floats and chars.
/// </summary>
public class TypeTests
{
    [Fact]
    public void StoresBitsets()
    {
        Bitset bits = new Bitset([true, false, true]);
        Assert.Equal(3, bits.Count);
        Assert.True(bits[2]);
        BitsetFields value = new BitsetFields
        {
            One = bits,
            Three = [new Bitset(), bits],
            Four = [],
        };
        string json = "{\"one\":[true,false,true],\"three\":[[],[true,false,true]],\"four\":[]}";
        Assert.Equal(json, value.ToJson());
        Assert.Equal(value, BitsetFields.Decode(value.Encode()));
        Assert.True(new Bitset([false]) < new Bitset([true]));
        Assert.True(new Bitset() < new Bitset([false]));
    }

    [Fact]
    public void RejectsBitsetsWithoutTheirEndMarker()
    {
        byte[] bytes = [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0];
        Assert.Throws<PacketException>(() => BitsetMessage.Decode(bytes));
    }

    [Fact]
    public void StoresTimesOfDay()
    {
        Hours hours = new Hours
        {
            Opens = new ProtoPacket.TimeOfDay(9, 0, 0, 0),
            Closes = ProtoPacket.TimeOfDay.FromTimeOnly(new TimeOnly(17, 30)),
        };
        Assert.Equal("{\"opens\":\"09:00:00\",\"closes\":\"17:30:00\"}", hours.ToJson());
        Assert.Equal(hours, Hours.Decode(hours.Encode()));
        Assert.Equal(new TimeOnly(17, 30), hours.Closes.ToTimeOnly());
        byte[] day = BitConverter.GetBytes(ProtoPacket.TimeOfDay.Day);
        Assert.Equal(PacketError.InvalidTimeOfDay, Assert.Throws<PacketException>(
            () => Hours.Decode([.. day, .. day])).Reason);
        string json = "{\"opens\":\"24:00:00\",\"closes\":\"00:00:00\"}";
        Assert.Throws<PacketException>(() => Hours.FromJson(json));
    }

    [Fact]
    public void StoresTimes()
    {
        TimeFields value = new TimeFields
        {
            One = Nanotime.FromDateTimeOffset(
                new DateTimeOffset(2024, 2, 29, 1, 2, 3, TimeSpan.Zero)),
            Two = new Microtime(-1),
            Three = new Millitime(0),
            Four = Date.FromDateOnly(new DateOnly(1969, 12, 31)),
            Five = Duration.FromTimeSpan(TimeSpan.FromSeconds(1.5)),
        };
        Assert.Equal(value, TimeFields.FromJson(value.ToJson()));
        Assert.Equal(value, TimeFields.Decode(value.Encode()));
        Assert.Equal(-1, value.Four.Days);
    }

    [Fact]
    public void WritesFloatsLikeRust()
    {
        FloatFields value = new FloatFields { One = 16777216f, Two = 9007199254740992 };
        Assert.Equal("{\"one\":16777216.0,\"two\":9007199254740992.0}", value.ToJson());
        value = new FloatFields { One = 1e-7f, Two = 1e300 };
        Assert.Equal("{\"one\":1e-7,\"two\":1e+300}", value.ToJson());
        value = new FloatFields { One = -0.0f, Two = -0.0 };
        Assert.Equal("{\"one\":0.0,\"two\":0.0}", value.ToJson());
        Assert.Equal(value, FloatFields.FromJson(value.ToJson()));
    }

    [Fact]
    public void RejectsInvalidChars()
    {
        GeneralFields value = new GeneralFields
        {
            One = true,
            Two = Guid.Empty,
            Three = new System.Text.Rune('a'),
            Four = "",
        };
        byte[] bytes = value.Encode();
        bytes[17] = 0xd8;
        bytes[18] = 0;
        PacketException exception = Assert.Throws<PacketException>(
            () => GeneralFields.Decode(bytes));
        Assert.Equal(PacketError.InvalidChar, exception.Reason);
    }
}
