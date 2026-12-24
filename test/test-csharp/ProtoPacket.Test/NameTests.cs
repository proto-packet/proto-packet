using System;
using ProtoPacket.Renamed.Renames;
using ProtoPacket.Test.Enums.Cases;
using ProtoPacket.Test.GenericNames.Variants;
using Xunit;
using MessageNames = ProtoPacket.Test.Messages.Names;
using StructNames = ProtoPacket.Test.Structs.Names;
using VariantNames = ProtoPacket.Test.Variants.Names;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the names of the generated code, where a conflict gets a trailing <c>_</c>.
/// </summary>
public class NameTests
{
    [Fact]
    public void EscapesStructFieldsNamedLikeMembers()
    {
        StructNames.FunctionNames value = new StructNames.FunctionNames
        {
            New = 1,
            Decode_ = 2,
            AsBytes = 3,
            Min = 4,
            Into = 5,
        };
        string json = "{\"new\":1,\"decode\":2,\"as_bytes\":3,\"min\":4,\"into\":5}";
        Assert.Equal(json, value.ToJson());
        Assert.Equal(value, StructNames.FunctionNames.Decode(value.Encode()));
        Assert.Equal(7, new StructNames.KeywordNames { Option = 7 }.Option);
        Assert.Equal(2, new StructNames.ClearNames { Name = 1, ClearName = 2 }.ClearName);
    }

    [Fact]
    public void EscapesMessageFieldsNamedLikeMembers()
    {
        MessageNames.FunctionNames value = new MessageNames.FunctionNames
        {
            UnknownFields_ = 5,
            Default = 1,
        };
        Assert.Equal("{\"default\":1,\"unknown_fields\":5}", value.ToJson());
        Assert.Equal(0, value.UnknownFields.Count);
        Assert.Equal(value, MessageNames.FunctionNames.Decode(value.Encode()));
    }

    [Fact]
    public void EscapesMessageFieldsNamedLikeTheFunctionsOfFields()
    {
        FieldNames native = new FieldNames { GetField_ = 1, RemoveField_ = 2, RemoveUnknownFields_ = 3 };
        Assert.Equal("{\"get_field\":1,\"remove_field\":2,\"others\":3}", native.ToJson());
        FieldNamesBuf buf = FieldNamesBuf.From(native);
        foreach (IFieldNamesView view in new IFieldNamesView[] { native, buf.AsRef(), buf })
        {
            Assert.Equal(view.GetField_, view.GetField(1));
            Assert.Equal(view.RemoveField_, view.GetField(2));
            Assert.Equal(view.RemoveUnknownFields_, view.GetField(3));
        }
        foreach (IMessage message in new IMessage[] { native, buf })
        {
            Assert.True(message.RemoveField(1));
            message.RemoveUnknownFields();
        }
        Assert.Equal(new FieldNames { RemoveField_ = 2, RemoveUnknownFields_ = 3 }, native);
        Assert.Equal(native, buf.Decode());
    }

    [Fact]
    public void KeepsVariantCasesNamedLikeForms()
    {
        VariantNames.FunctionNames value = new VariantNames.FunctionNames.Variant(3);
        Assert.Equal("{\"Variant\":3}", value.ToJson());
        Assert.Equal(value, VariantNames.FunctionNames.Decode(value.Encode()));
        VariantNames.EmptyFormNames empty = new VariantNames.EmptyFormNames.View();
        Assert.Equal("\"View\"", empty.ToJson());
        VariantNames.EmptyFormNames read = VariantNames.EmptyFormNames.FromJson("\"View\"");
        Assert.IsType<VariantNames.EmptyFormNames.View>(read);
    }

    [Fact]
    public void KeepsEnumCases()
    {
        Assert.Equal(1, (ushort)FormNames.Ref);
        Assert.Equal(3, (ushort)ManyCases.Three);
        Assert.Empty(Enum.GetValues<NoCases>());
    }

    [Fact]
    public void KeepsGenericNames()
    {
        E value = new E.None();
        Assert.Equal("\"None\"", value.ToJson());
        Assert.Equal(value, E.Decode(value.Encode()));
        Assert.Equal("{\"One\":2}", new A.One(2).ToJson());
    }

    [Fact]
    public void EscapesNamespacesNamedLikeTheirTypes()
    {
        Assert.Equal("ProtoPacket.Test.Structs.Empty_", typeof(Structs.Empty_.Empty).Namespace);
        Assert.Equal("ProtoPacket.Test.Messages.Empty_", typeof(Messages.Empty_.Empty).Namespace);
        Assert.Equal("ProtoPacket.Test.Structs.Nested", typeof(Structs.Nested.Point).Namespace);
    }
}
