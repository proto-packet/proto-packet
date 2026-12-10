using System;
using System.Linq;
using ProtoPacket.Test.Enums.Colors;
using ProtoPacket.Test.Enums.Fields;
using ProtoPacket.Test.Messages.Versions;
using Shape = ProtoPacket.Test.Structs.OptionalValues_.Shape;
using ShapeBuilder = ProtoPacket.Test.Structs.OptionalValues_.ShapeBuilder;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the fields, the cases and the tag numbers the types don't know, which are kept.
/// </summary>
public class UnknownTests
{
    [Fact]
    public void KeepsUnknownMessageFields()
    {
        VersionTwo two = new VersionTwo
        {
            IsNew = true,
            Id = 7,
            Score = 1.5f,
            Name = "a",
            Notes = ["b"],
        };
        byte[] bytes = two.Encode();
        VersionOne one = VersionOne.Decode(bytes);
        Assert.Equal(7u, one.Id);
        Assert.Equal([1, 3, 5], [.. one.UnknownFields.Select(field => (int)field.Key)]);
        Assert.Equal(bytes, one.Encode());
        string json = "{\"id\":7,\"name\":\"a\",\"1\":\"AQ==\",\"3\":\"AADAPw==\","
            + "\"5\":\"AQAAAGI=\"}";
        Assert.Equal(json, one.ToJson());
        Assert.Equal(bytes, VersionOne.FromJson(json).Encode());
        Assert.Equal(two, VersionTwo.Decode(VersionOne.FromJson(json).Encode()));
    }

    [Fact]
    public void ReadsKnownMessageFieldsByTagNumber()
    {
        VersionOne one = VersionOne.FromJson("{\"2\":\"BwAAAA==\",\"other\":[1]}");
        Assert.Equal(7u, one.Id);
        Assert.Equal(0, one.UnknownFields.Count);
        Assert.Throws<PacketException>(() => VersionOne.FromJson("{\"id\":7,\"2\":\"BwAAAA==\"}"));
    }

    [Fact]
    public void RejectsUnknownFieldsWithKnownTags()
    {
        VersionOne one = new VersionOne { Id = 7 };
        one.UnknownFields.Add(2, [8, 0, 0, 0]);
        PacketException exception = Assert.Throws<PacketException>(() => one.Encode());
        Assert.Equal(PacketError.InvalidMessage, exception.Reason);
    }

    [Fact]
    public void KeepsUnknownVariantCases()
    {
        byte[] bytes = [9, 0, 1, 2, 3];
        Shape shape = Shape.Decode(bytes);
        Shape.Unrecognized unrecognized = Assert.IsType<Shape.Unrecognized>(shape);
        Assert.Equal(9, unrecognized.TagNumber);
        Assert.Equal(bytes, shape.Encode());
        Assert.Equal("{\"9\":\"AQID\"}", shape.ToJson());
        Assert.Equal(shape, Shape.FromJson("{\"9\":\"AQID\"}"));
        Assert.Equal(new Shape.Circle(5), Shape.FromJson("{\"1\":\"BQAAAA==\"}"));
    }

    [Fact]
    public void KeepsUnknownEnumTags()
    {
        EnumFields value = EnumFields.Decode(Convert.FromHexString("0400ffffffffff"));
        Assert.Equal((Color)4, value.One);
        Assert.Equal((Color)65535, value.Two);
        Assert.Equal("{\"one\":4,\"two\":65535,\"three\":255,\"four\":\"Max\"}", value.ToJson());
        EnumFields read = EnumFields.FromJson("{\"one\":\"2\",\"three\":0,\"four\":1}");
        Assert.Equal(Color.Green, read.One);
    }

    [Fact]
    public void RejectsTheTagNumberZero()
    {
        EnumFields value = new EnumFields { One = default, Three = 0, Four = Level.Low };
        PacketException exception = Assert.Throws<PacketException>(() => value.Encode());
        Assert.Equal(PacketError.InvalidEnum, exception.Reason);
        Assert.Equal(PacketError.InvalidEnum, Assert.Throws<PacketException>(
            () => EnumFields.Decode(Convert.FromHexString("00000000000100"))).Reason);
        Assert.Equal(PacketError.InvalidVariant, Assert.Throws<PacketException>(
            () => Shape.Decode([0, 0, 1])).Reason);
        Assert.Throws<ArgumentException>(() => new Shape.Unrecognized(0, [1]));
        Assert.Throws<ArgumentException>(() => new ShapeBuilder.Unrecognized(0, new byte[] { 1 }));
    }

    [Fact]
    public void RejectsAnUnrecognizedCaseWithAKnownTagNumber()
    {
        Assert.Throws<ArgumentException>(() => new Shape.Unrecognized(1, [5, 0, 0, 0]));
        Assert.Throws<ArgumentException>(
            () => new ShapeBuilder.Unrecognized(1, new byte[] { 5, 0, 0, 0 }));
    }
}
