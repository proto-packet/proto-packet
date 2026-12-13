using System;
using System.Reflection;
using ProtoPacket.Test.Deprecated;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests that the deprecated types, fields, cases and calls are obsolete, so their users get a warning.
/// </summary>
/// <remarks>
/// The deprecated types are found by name, since naming them in code is the warning.
/// </remarks>
public class DeprecatedTests
{
    private const string Namespace = "ProtoPacket.Test.Deprecated.";

    [Theory]
    [InlineData("OldPoint")]
    [InlineData("OldPointCodec")]
    [InlineData("OldPointRef")]
    [InlineData("OldPointBuf")]
    [InlineData("OldPointMut")]
    [InlineData("OldPointBuilder")]
    [InlineData("IOldPointView")]
    [InlineData("OldLabel")]
    [InlineData("OldLabelRef")]
    [InlineData("OldLabelBuf")]
    [InlineData("OldLabelBuilder")]
    [InlineData("IOldLabelView")]
    [InlineData("IOldGreeter`1")]
    [InlineData("OldGreeterService`1")]
    [InlineData("OldGreeterClient")]
    [InlineData("Amount+OldNumber")]
    [InlineData("Amount+Nothing")]
    [InlineData("AmountBuilder+OldNumber")]
    [InlineData("AmountBuilder+Nothing")]
    public void MarksTypes(string name)
    {
        Assert.True(IsObsolete(SchemaType(name)), name);
    }

    [Theory]
    [InlineData("Holder")]
    [InlineData("Sizes")]
    [InlineData("Label")]
    [InlineData("Level")]
    [InlineData("Amount")]
    [InlineData("Amount+Number")]
    [InlineData("IPinger`1")]
    [InlineData("PingerClient")]
    [InlineData("Keyword")]
    public void LeavesTypes(string name)
    {
        Assert.False(IsObsolete(SchemaType(name)), name);
    }

    [Theory]
    [InlineData("SizesRef", "OldWidth")]
    [InlineData("SizesRef", "OldNames")]
    [InlineData("SizesBuf", "SetOldWidth")]
    [InlineData("SizesMut", "SetOldWidth")]
    [InlineData("ISizesView", "OldWidth")]
    [InlineData("Label", "OldText")]
    [InlineData("LabelRef", "OldText")]
    [InlineData("LabelBuf", "SetOldText")]
    [InlineData("LabelBuilder", "OldText")]
    [InlineData("ILabelView", "OldText")]
    [InlineData("Level", "Medium")]
    [InlineData("AmountRef", "TryGetOldNumber")]
    [InlineData("AmountRef", "IsNothing")]
    [InlineData("AmountBuf", "SetOldNumber")]
    [InlineData("AmountBuf", "SetNothing")]
    [InlineData("IAmountView", "TryGetOldNumber")]
    [InlineData("IAmountView", "IsNothing")]
    [InlineData("IPinger`1", "OldPingAsync")]
    [InlineData("PingerClient", "OldPingAsync")]
    public void MarksMembers(string type, string member)
    {
        Assert.True(IsObsolete(Member(type, member)), $"{type}.{member}");
    }

    /// <summary>
    /// Checks the members that aren't obsolete, like a required property, which C# doesn't let be.
    /// </summary>
    [Theory]
    [InlineData("Sizes", "OldWidth")]
    [InlineData("SizesBuilder", "OldWidth")]
    [InlineData("Sizes", "Width")]
    [InlineData("SizesBuf", "SetWidth")]
    [InlineData("Label", "Text")]
    [InlineData("Level", "Low")]
    [InlineData("AmountRef", "TryGetNumber")]
    [InlineData("IAmountView", "TryGetNumber")]
    [InlineData("IPinger`1", "PingAsync")]
    [InlineData("Keyword", "Deprecated")]
    public void LeavesMembers(string type, string member)
    {
        Assert.False(IsObsolete(Member(type, member)), $"{type}.{member}");
    }

    [Fact]
    public void UsesDeprecatedTypes()
    {
        Holder holder = Holder.FromJson("""{"point":{"x":1}}""");
        Assert.Equal("""{"point":{"x":1}}""", holder.ToJson());
    }

    private static Type SchemaType(string name)
    {
        return typeof(Holder).Assembly.GetType(Namespace + name, true)!;
    }

    private static MemberInfo Member(string type, string member)
    {
        return Assert.Single(SchemaType(type).GetMember(member));
    }

    private static bool IsObsolete(MemberInfo member)
    {
        return member.IsDefined(typeof(ObsoleteAttribute), false);
    }
}
