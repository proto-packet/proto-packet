using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using ProtoPacket.Codecs;
using ProtoPacket.Test.Messages.Versions;
using ProtoPacket.Test.Tests.Support;
using Xunit;
using NestedMessages = ProtoPacket.Test.Messages.Nested;
using OptionalMessages = ProtoPacket.Test.Messages.OptionalFields;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the functions of messages that get and remove fields by their tag numbers.
/// </summary>
public class FieldTests
{
    /// <summary>
    /// The fields that messages are made of, as their tag numbers in order and their values.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The tag numbers are on both sides of 64, which is the last one that is a bit.</item>
    /// <item>Each type knows some of the fields, and the values of the others can be any bytes.</item>
    /// </list>
    /// </remarks>
    private static readonly (ushort Tag, byte[] Value)[] RawFields =
    [
        (1, [1, 0, 0, 0]),
        (2, [2, 0, 0, 0]),
        (64, []),
        (65, [1, 2, 3]),
        (ushort.MaxValue, [4, 0, 0, 0]),
    ];

    /// <summary>
    /// The tag numbers that no message of the raw fields has.
    /// </summary>
    private static readonly ushort[] AbsentTags = [0, 4, 63, 66];

    /// <summary>
    /// Gets the vectors of each type of message.
    /// </summary>
    public static TheoryData<string, string[]> MessageVectors()
    {
        TheoryData<string, string[]> data = [];
        foreach (object[] row in Vectors.ByType())
        {
            string type = (string)row[0];
            if (typeof(IMessage).IsAssignableFrom(SchemaTypes.All[type].Type))
            {
                data.Add(type, (string[])row[1]);
            }
        }
        return data;
    }

    [Theory]
    [MemberData(nameof(MessageVectors))]
    public void GetsAndRemovesFields(string type, string[] hexes)
    {
        byte[][] encodings = [.. hexes.Select(Convert.FromHexString)];
        SchemaTypes.CallWithRef(typeof(FieldTests), nameof(CheckMessages), type, [encodings]);
    }

    /// <summary>
    /// Checks each message that has some of the raw fields, as types that know some, high and none of them.
    /// </summary>
    [Theory]
    [InlineData("messages.versions.VersionOne")]
    [InlineData("messages.tags.EdgeTags")]
    [InlineData("messages.empty.Empty")]
    public void GetsAndRemovesRawFields(string type)
    {
        byte[][] encodings =
        [
            .. Enumerable.Range(0, 1 << RawFields.Length)
                .Select(present => RawFields.Where((_, index) => (present & (1 << index)) != 0))
                .Select(Encode),
        ];
        SchemaTypes.CallWithRef(typeof(FieldTests), nameof(CheckMessages), type, [encodings]);
    }

    [Fact]
    public void GetsFieldsOfAnyForm()
    {
        VersionOne native = new VersionOne { Id = 7, Name = "a" };
        native.UnknownFields.Add(9, [1, 2]);
        VersionOneRef reference = VersionOneRef.Create(native.Encode());
        foreach (IVersionOneView view in new IVersionOneView[] { native, reference, VersionOneBuf.From(native) })
        {
            Assert.Equal(7u, view.GetField(2));
            Assert.Equal("a", view.GetField(4));
            Assert.Null(view.GetField(3));
        }

        // the bytes of an unknown field aren't copied
        Assert.Same(native.UnknownFields[0].Value, native.GetField(9));
        ReadOnlyMemory<byte> value = Assert.IsType<ReadOnlyMemory<byte>>(reference.GetField(9));
        Assert.True(reference.Bytes[^2..].Equals(value));
    }

    [Fact]
    public void KeepsPresentFieldsWithoutValues()
    {
        OptionalMessages.GeneralFields native = new OptionalMessages.GeneralFields
        {
            One = new Option<bool?>(null),
        };
        OptionalMessages.GeneralFieldsBuf buf = OptionalMessages.GeneralFieldsBuf.From(native);
        foreach (IMessageView view in new IMessageView[] { native, buf.AsRef(), buf })
        {
            Assert.Equal(new Option<bool?>(null), view.GetField(1));
            Assert.Null(view.GetField(2));
        }
        foreach (IMessage message in new IMessage[] { native, buf })
        {
            Assert.True(message.RemoveField(1));
            Assert.Null(message.GetField(1));
            Forms.AssertEncodes(message, []);
        }
    }

    [Fact]
    public void KeepsUnknownFieldsOfNestedMessages()
    {
        byte[] label = Encode([(1, [.. "text"u8]), (2, [.. "unknown"u8])]);
        byte[] bytes = Encode([(3, label), (6, [.. "unknown"u8])]);
        NestedMessages.NamedFields native = NestedMessages.NamedFields.Decode(bytes);
        NestedMessages.NamedFieldsBuf buf = NestedMessages.NamedFieldsBuf.Create(bytes);
        foreach (IMessage message in new IMessage[] { native, buf })
        {
            message.RemoveUnknownFields();
            Forms.AssertEncodes(message, Encode([(3, label)]));
        }
        Assert.Equal(1, native.Three!.UnknownFields.Count);
    }

    /// <summary>
    /// Checks each field and each absent tag number of the messages of the <paramref name="encodings"/>.
    /// </summary>
    private static void CheckMessages<T, TRef, TCodec>(byte[][] encodings)
        where T : class, IMessage, new()
        where TRef : struct, IMessageView
        where TCodec : IRefCodec<T, TRef>
    {
        Dictionary<ushort, PropertyInfo> properties = FindProperties<T, TCodec>(encodings);
        foreach (byte[] bytes in encodings)
        {
            List<(ushort Tag, byte[] Value)> fields = ReadFields(bytes);
            Assert.Equal(Forms.Hex(bytes), Forms.Hex(Encode(fields)));
            foreach (ushort tag in fields.Select(field => field.Tag).Union(properties.Keys).Union(AbsentTags))
            {
                CheckField<T, TRef, TCodec>(fields, tag, properties.GetValueOrDefault(tag));
            }
            CheckUnknownFields<T, TCodec>(fields, properties.Keys);
        }
    }

    /// <summary>
    /// Checks that each form of the message of the <paramref name="fields"/> gets and removes the field with the <paramref name="tag"/>.
    /// </summary>
    /// <remarks>
    /// The <paramref name="property"/> is <c>null</c> if the type doesn't know the field.
    /// </remarks>
    private static void CheckField<T, TRef, TCodec>(
        List<(ushort Tag, byte[] Value)> fields, ushort tag, PropertyInfo? property)
        where T : class, IMessage
        where TRef : struct, IMessageView
        where TCodec : IRefCodec<T, TRef>
    {
        byte[] bytes = Encode(fields);
        byte[] others = Encode(fields.Where(field => field.Tag != tag));
        T native = Packet.Decode<T, TCodec>(bytes);
        IMessage buf = CreateBuf<T>(bytes);
        bool isPresent = fields.Exists(field => field.Tag == tag);
        object? value = isPresent && property is not null
            ? property.GetValue(native)
            : fields.Find(field => field.Tag == tag).Value;
        string path = $"{Forms.Hex(bytes)}: {tag}";
        Assert.Equal(value, native.GetField(tag));
        Forms.AssertRef(value, Packet.Ref<T, TRef, TCodec>(bytes).GetField(tag), path);
        Forms.AssertRef(value, buf.GetField(tag), path);
        foreach (IMessage message in new[] { native, buf })
        {
            Assert.Equal(isPresent, message.RemoveField(tag));
            Assert.False(message.RemoveField(tag));
            Assert.Null(message.GetField(tag));
            Forms.AssertEncodes(message, others);
        }
    }

    /// <summary>
    /// Checks that each form of the message of the <paramref name="fields"/> removes the ones without the <paramref name="knownTags"/>.
    /// </summary>
    private static void CheckUnknownFields<T, TCodec>(
        List<(ushort Tag, byte[] Value)> fields, IReadOnlyCollection<ushort> knownTags)
        where T : class, IMessage
        where TCodec : ICodec<T>
    {
        byte[] bytes = Encode(fields);
        byte[] known = Encode(fields.Where(field => knownTags.Contains(field.Tag)));
        foreach (IMessage message in new[] { Packet.Decode<T, TCodec>(bytes), CreateBuf<T>(bytes) })
        {
            message.RemoveUnknownFields();
            Forms.AssertEncodes(message, known);
        }
    }

    /// <summary>
    /// Finds the property of each field that a message of the <paramref name="encodings"/> has, by its tag number.
    /// </summary>
    /// <remarks>
    /// The tag number is the one of a message with only that property.
    /// </remarks>
    private static Dictionary<ushort, PropertyInfo> FindProperties<T, TCodec>(byte[][] encodings)
        where T : class, new()
        where TCodec : ICodec<T>
    {
        Dictionary<ushort, PropertyInfo> properties = [];
        foreach (T native in encodings.Select(bytes => Packet.Decode<T, TCodec>(bytes)))
        {
            foreach (PropertyInfo property in typeof(T).GetProperties().Where(property => property.CanWrite))
            {
                T message = new T();
                property.SetValue(message, property.GetValue(native));
                foreach ((ushort tag, _) in ReadFields(Packet.Encode<T, TCodec>(message)))
                {
                    properties[tag] = property;
                }
            }
        }
        return properties;
    }

    /// <summary>
    /// Creates the buffer of the message of the native type in the <paramref name="bytes"/>.
    /// </summary>
    private static IMessage CreateBuf<T>(byte[] bytes)
    {
        return (IMessage)Forms.BufCreator(SchemaTypes.Form(typeof(T), "Buf"))(bytes);
    }

    /// <summary>
    /// Encodes the message of the <paramref name="fields"/>, which are in the order of their tag numbers.
    /// </summary>
    private static byte[] Encode(IEnumerable<(ushort Tag, byte[] Value)> fields)
    {
        (ushort Tag, byte[] Value)[] sorted = [.. fields];
        if (sorted.Length == 0)
        {
            return [];
        }
        ushort[] highTags = [.. sorted.Select(field => field.Tag).Where(tag => tag > 64)];
        ulong bits = 0;
        foreach ((ushort tag, _) in sorted[..^highTags.Length])
        {
            bits |= 1UL << (tag - 1);
        }
        using MemoryStream stream = new MemoryStream();
        using BinaryWriter writer = new BinaryWriter(stream);
        writer.Write((ushort)highTags.Length);
        writer.Write(bits);
        foreach (ushort tag in highTags)
        {
            writer.Write(tag);
        }
        int end = 4 * (sorted.Length - 1);
        foreach ((_, byte[] value) in sorted[..^1])
        {
            end += value.Length;
            writer.Write(end);
        }
        foreach ((_, byte[] value) in sorted)
        {
            writer.Write(value);
        }
        return stream.ToArray();
    }

    /// <summary>
    /// Reads the tag number and the value of each field of the message in the <paramref name="bytes"/>.
    /// </summary>
    private static List<(ushort Tag, byte[] Value)> ReadFields(byte[] bytes)
    {
        List<(ushort Tag, byte[] Value)> fields = [];
        MessageReader reader = new MessageReader(bytes);
        while (reader.Next(out ushort tag, out ReadOnlySpan<byte> value))
        {
            fields.Add((tag, value.ToArray()));
        }
        return fields;
    }
}
