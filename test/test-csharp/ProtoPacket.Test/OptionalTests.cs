using ProtoPacket.Test.Messages.Nested;
using ProtoPacket.Test.Structs.OptionalValues_;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the optional values, as fields and as elements.
/// </summary>
public class OptionalTests
{
    [Fact]
    public void KeepsAbsentAndNullOptionsApart()
    {
        OptionalValues absent = Values(default, default);
        OptionalValues none = Values(new Option<byte?>(null), new Option<string?>(null));
        OptionalValues some = Values(new Option<byte?>(3), new Option<string?>(""));
        Assert.DoesNotContain("four", absent.ToJson());
        Assert.Contains("\"four\":null,\"five\":null", none.ToJson());
        Assert.Contains("\"four\":3,\"five\":\"\"", some.ToJson());
        foreach (OptionalValues value in new[] { absent, none, some })
        {
            Assert.Equal(value, OptionalValues.Decode(value.Encode()));
            Assert.Equal(value, OptionalValues.FromJson(value.ToJson()));
        }
        Assert.NotEqual(absent, none);
    }

    [Fact]
    public void ReadsOptionalElements()
    {
        string json = "{\"one\":[1,null],\"two\":[null,\"\",\"a\"],"
            + "\"three\":[[null,\"x\"],[2,null]],"
            + "\"six\":[null,\"Green\"],\"seven\":[null,{\"Name\":\"b\"}],\"eight\":[true,null]}";
        OptionalValues value = OptionalValues.FromJson(json);
        Assert.Equal([1u, null], value.One);
        Assert.True(value.Two is [null, "", "a"]);
        Assert.Equal("x", value.Three[default]);
        Assert.Null(value.Three[new Option<byte>(2)]);
        Assert.Equal([null, Color.Green], value.Six);
        Assert.Equal([null, new Shape.Name("b")], value.Seven);
        Assert.Equal([true, null], value.Eight);
        Assert.Equal(json, value.ToJson());
    }

    [Fact]
    public void LeavesAbsentMessageFieldsOut()
    {
        Label value = new Label();
        Assert.Equal("{}", value.ToJson());
        Assert.Equal(value, Label.Decode(value.Encode()));
    }

    /// <summary>
    /// Creates the optional values, with the fields of optional types.
    /// </summary>
    private static OptionalValues Values(Option<byte?> four, Option<string?> five)
    {
        return new OptionalValues
        {
            One = [],
            Two = [null, null, null],
            Three = [],
            Four = four,
            Five = five,
            Six = [],
            Seven = [],
            Eight = [null, null],
        };
    }
}
