using System;
using System.Buffers;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using ProtoPacket.Test.Structs.Nested;
using Xunit;

namespace ProtoPacket.Test.Tests.Support;

/// <summary>
/// Checks the forms of the generated types against their native values: refs, views and encodings.
/// </summary>
internal static class Forms
{
    private static readonly Assembly Schema = typeof(Point).Assembly;

    /// <summary>
    /// Creates a buffer of a copy of the <paramref name="bytes"/>.
    /// </summary>
    public delegate object CreateBuf(ReadOnlySpan<byte> bytes);

    /// <summary>
    /// Gets the <c>Create</c> function of the <paramref name="buf"/> type.
    /// </summary>
    public static CreateBuf BufCreator(Type buf)
    {
        MethodInfo create = buf.GetMethod("Create")!;
        return (CreateBuf)Delegate.CreateDelegate(typeof(CreateBuf), create);
    }

    /// <summary>
    /// Calls the function with the <paramref name="name"/> and no parameters of the <paramref name="form"/>.
    /// </summary>
    public static object Call(object form, string name)
    {
        return form.GetType().GetMethod(name, Type.EmptyTypes)!.Invoke(form, null)!;
    }

    /// <summary>
    /// Checks that the <paramref name="form"/> encodes to the <paramref name="bytes"/>, and to a writer.
    /// </summary>
    /// <remarks>
    /// The arrays of the pool are filled first, so a byte that isn't written shows.
    /// </remarks>
    public static void AssertEncodes(object form, byte[] bytes)
    {
        Type type = form.GetType();
        MethodInfo encode = type.GetMethod("Encode", Type.EmptyTypes)!;
        MethodInfo encodeTo = type.GetMethod("Encode", [typeof(IBufferWriter<byte>)])!;
        foreach (byte fill in new byte[] { 0x00, 0xFF, 0xAA })
        {
            Fill(fill);
            Assert.Equal(Hex(bytes), Hex((byte[])encode.Invoke(form, null)!));
            Fill(fill);
            ArrayBufferWriter<byte> writer = new ArrayBufferWriter<byte>();
            writer.GetSpan(bytes.Length + 3).Fill(fill);
            encodeTo.Invoke(form, [writer]);
            Assert.Equal(Hex(bytes), Hex(writer.WrittenSpan.ToArray()));
            Assert.Equal([fill, fill, fill], writer.GetSpan(3)[..3].ToArray());
        }
    }

    /// <summary>
    /// Gets the hex of the <paramref name="bytes"/>.
    /// </summary>
    public static string Hex(byte[] bytes)
    {
        return Convert.ToHexStringLower(bytes);
    }

    /// <summary>
    /// Checks that each getter of the <paramref name="reference"/> has the value of the <paramref name="native"/> value, deeply.
    /// </summary>
    public static void AssertRef(object? native, object? reference, string path)
    {
        if (native is null || reference is null)
        {
            Assert.True(native is null && reference is null, $"{path}: {native} & {reference}");
            return;
        }
        Type type = native.GetType();
        if (PacketType(type) is { } packet)
        {
            AssertPacketRef(packet, native, reference, path);
        }
        else if (native is byte[] bytes)
        {
            Assert.Equal(Hex(bytes), Hex(Assert.IsType<ReadOnlyMemory<byte>>(reference).ToArray()));
        }
        else if (native is string || type.IsEnum || type.IsPrimitive)
        {
            Assert.Equal(native, reference);
        }
        else if (IsGeneric(type, typeof(Option<>)))
        {
            bool present = (bool)Get(native, "HasValue")!;
            Assert.Equal(present, (bool)Get(reference, "HasValue")!);
            if (present)
            {
                AssertRef(Get(native, "Value"), Get(reference, "Value"), $"{path}.Value");
            }
        }
        else if (native is IDictionary map)
        {
            AssertMapRef(map, reference, path);
        }
        else if (IsGeneric(type, typeof(SortedSet<>)))
        {
            AssertSetRef((IEnumerable)native, reference, path);
        }
        else if (native is IList list)
        {
            AssertListRef(list, reference, path);
        }
        else
        {
            Assert.Equal(native, reference);
        }
    }

    /// <summary>
    /// Checks the ref of a struct, a message or a variant of the <paramref name="packet"/> type.
    /// </summary>
    private static void AssertPacketRef(Type packet, object native, object reference, string path)
    {
        Type refType = SchemaTypes.Form(packet, "Ref");
        Assert.IsType(refType, reference);
        Assert.Equal(native, Call(reference, "Decode"));
        Type view = SchemaTypes.View(packet);
        if (packet.IsAbstract)
        {
            AssertVariantRef(packet, view, native, reference, path);
            return;
        }
        foreach (PropertyInfo property in view.GetProperties())
        {
            object? value = NativeProperty(packet, property.Name).GetValue(native);
            object? read = refType.GetProperty(property.Name)!.GetValue(reference);
            AssertRef(value, read, $"{path}.{property.Name}");
        }
        PropertyInfo? unknown = refType.GetProperty("UnknownFields");
        if (unknown?.PropertyType == typeof(UnknownFieldsRef))
        {
            UnknownFields fields = (UnknownFields)packet.GetProperty("UnknownFields")!.GetValue(native)!;
            UnknownFieldsRef read = (UnknownFieldsRef)unknown.GetValue(reference)!;
            Assert.Equal(fields.Count, read.Count);
            Assert.Equal(
                fields.Select(field => (field.Key, Hex(field.Value))),
                read.Select(field => (field.Key, Hex(field.Value.ToArray()))));
            foreach (KeyValuePair<ushort, byte[]> field in fields)
            {
                Assert.True(read.TryGetValue(field.Key, out ReadOnlyMemory<byte> value));
                Assert.Equal(Hex(field.Value), Hex(value.ToArray()));
            }
        }
    }

    /// <summary>
    /// Checks the ref of a variant: its tag number and each case.
    /// </summary>
    private static void AssertVariantRef(
        Type packet, Type view, object native, object reference, string path)
    {
        Type refType = reference.GetType();
        Assert.Equal(view.GetProperty("TagNumber")!.GetValue(native), Get(reference, "TagNumber"));
        foreach (MethodInfo method in view.GetMethods().Where(method => !method.IsSpecialName))
        {
            Type caseType = packet.GetNestedType(method.Name["TryGet".Length..])!;
            object?[] args = [null];
            bool found = (bool)refType.GetMethod(method.Name)!.Invoke(reference, args)!;
            Assert.Equal(caseType.IsInstanceOfType(native), found);
            if (found)
            {
                AssertRef(Get(native, "Value"), args[0], $"{path}.{caseType.Name}");
            }
        }
        foreach (PropertyInfo property in view.GetProperties().Where(IsCaseCheck))
        {
            Type caseType = packet.GetNestedType(property.Name["Is".Length..])!;
            Assert.Equal(caseType.IsInstanceOfType(native), Get(reference, property.Name));
        }
    }

    /// <summary>
    /// Checks the ref of a list or an array: its count, its elements by index and its enumeration.
    /// </summary>
    private static void AssertListRef(IList list, object reference, string path)
    {
        Assert.Equal(list.Count, Get(reference, "Count"));
        PropertyInfo item = reference.GetType().GetProperty("Item")!;
        List<object?> elements = [.. ((IEnumerable)reference).Cast<object?>()];
        Assert.Equal(list.Count, elements.Count);
        for (int index = 0; index < list.Count; index++)
        {
            AssertRef(list[index], item.GetValue(reference, [index]), $"{path}[{index}]");
            AssertRef(list[index], elements[index], $"{path}[{index}]");
        }
    }

    /// <summary>
    /// Checks the ref of a set: its count, its elements in order and the lookup of each element.
    /// </summary>
    private static void AssertSetRef(IEnumerable set, object reference, string path)
    {
        List<object?> expected = [.. set.Cast<object?>()];
        List<object?> elements = [.. ((IEnumerable)reference).Cast<object?>()];
        Assert.Equal(expected.Count, Get(reference, "Count"));
        Assert.Equal(expected.Count, elements.Count);
        MethodInfo contains = reference.GetType().GetMethod("Contains")!;
        for (int index = 0; index < expected.Count; index++)
        {
            AssertRef(expected[index], elements[index], $"{path}[{index}]");
            Assert.True((bool)contains.Invoke(reference, [expected[index]])!, $"{path}[{index}]");
        }
    }

    /// <summary>
    /// Checks the ref of a map: its count, its entries in order and the lookup of each key.
    /// </summary>
    private static void AssertMapRef(IDictionary map, object reference, string path)
    {
        Type refType = reference.GetType();
        List<object?> entries = [.. ((IEnumerable)reference).Cast<object?>()];
        Assert.Equal(map.Count, Get(reference, "Count"));
        Assert.Equal(map.Count, entries.Count);
        MethodInfo tryGet = refType.GetMethod("TryGetValue")!;
        MethodInfo containsKey = refType.GetMethod("ContainsKey")!;
        PropertyInfo item = refType.GetProperty("Item")!;
        int index = 0;
        foreach (DictionaryEntry entry in map)
        {
            string at = $"{path}[{index}]";
            object pair = entries[index]!;
            AssertRef(entry.Key, Get(pair, "Key"), $"{at}.Key");
            AssertRef(entry.Value, Get(pair, "Value"), $"{at}.Value");
            object?[] args = [entry.Key, null];
            Assert.True((bool)tryGet.Invoke(reference, args)!, at);
            AssertRef(entry.Value, args[1], $"{at}.Value");
            Assert.True((bool)containsKey.Invoke(reference, [entry.Key])!, at);
            AssertRef(entry.Value, item.GetValue(reference, [entry.Key]), $"{at}.Value");
            index++;
        }
    }

    /// <summary>
    /// Checks that the <paramref name="actual"/> view has the values of the <paramref name="expected"/> view, deeply.
    /// </summary>
    public static void AssertView(object? expected, object? actual, string path)
    {
        if (expected is null || actual is null)
        {
            Assert.True(expected is null && actual is null, $"{path}: {expected} & {actual}");
            return;
        }
        Type type = expected.GetType();
        if (ViewType(type) is { } view)
        {
            Assert.IsAssignableFrom(view, actual);
            AssertViewMembers(view, expected, actual, path);
        }
        else if (expected is ReadOnlyMemory<byte> bytes)
        {
            Assert.Equal(Hex(bytes.ToArray()), Hex(Assert.IsType<ReadOnlyMemory<byte>>(actual).ToArray()));
        }
        else if (expected is string || type.IsEnum || type.IsPrimitive)
        {
            Assert.Equal(expected, actual);
        }
        else if (IsGeneric(type, typeof(Option<>)))
        {
            bool present = (bool)Get(expected, "HasValue")!;
            Assert.Equal(present, (bool)Get(actual, "HasValue")!);
            if (present)
            {
                AssertView(Get(expected, "Value"), Get(actual, "Value"), $"{path}.Value");
            }
        }
        else if (IsGeneric(type, typeof(KeyValuePair<,>)))
        {
            AssertView(Get(expected, "Key"), Get(actual, "Key"), $"{path}.Key");
            AssertView(Get(expected, "Value"), Get(actual, "Value"), $"{path}.Value");
        }
        else if (expected is IEnumerable items)
        {
            List<object?> left = [.. items.Cast<object?>()];
            List<object?> right = [.. ((IEnumerable)actual).Cast<object?>()];
            Assert.Equal(left.Count, right.Count);
            for (int index = 0; index < left.Count; index++)
            {
                AssertView(left[index], right[index], $"{path}[{index}]");
            }
        }
        else
        {
            Assert.Equal(expected, actual);
        }
    }

    /// <summary>
    /// Checks each property and each <c>TryGet</c> function of the <paramref name="view"/>.
    /// </summary>
    private static void AssertViewMembers(Type view, object expected, object actual, string path)
    {
        foreach (PropertyInfo property in view.GetProperties())
        {
            AssertView(property.GetValue(expected), property.GetValue(actual), $"{path}.{property.Name}");
        }
        foreach (MethodInfo method in view.GetMethods().Where(method => !method.IsSpecialName))
        {
            object?[] left = [null];
            object?[] right = [null];
            bool found = (bool)method.Invoke(expected, left)!;
            Assert.Equal(found, (bool)method.Invoke(actual, right)!);
            if (found)
            {
                AssertView(left[0], right[0], $"{path}.{method.Name}");
            }
        }
    }

    /// <summary>
    /// Gets the generated struct, message or variant of the native <paramref name="type"/>, or <c>null</c> if it isn't one.
    /// </summary>
    /// <remarks>
    /// The type of a case of a variant is in the type of the variant.
    /// </remarks>
    private static Type? PacketType(Type type)
    {
        if (type.Assembly != Schema || type.IsEnum)
        {
            return null;
        }
        Type packet = type.IsNested ? type.DeclaringType! : type;
        return SchemaTypes.FindForm(packet, "Ref") is null ? null : packet;
    }

    /// <summary>
    /// Gets the view the <paramref name="type"/> implements, or <c>null</c> if it implements none.
    /// </summary>
    private static Type? ViewType(Type type)
    {
        return type.GetInterfaces().FirstOrDefault(
            view => view.Assembly == Schema && view.Name.EndsWith("View", StringComparison.Ordinal));
    }

    /// <summary>
    /// Gets the property of the native <paramref name="type"/> of the property of a form with the <paramref name="name"/>.
    /// </summary>
    /// <remarks>
    /// A property of a form has a trailing <c>_</c> when its native name is a name of the form.
    /// </remarks>
    private static PropertyInfo NativeProperty(Type type, string name)
    {
        return type.GetProperty(name) ?? type.GetProperty(name.TrimEnd('_'))!;
    }

    /// <summary>
    /// Checks if the <paramref name="property"/> of the view of a variant checks for an empty case.
    /// </summary>
    private static bool IsCaseCheck(PropertyInfo property)
    {
        return property.Name != "TagNumber";
    }

    /// <summary>
    /// Checks if the <paramref name="type"/> is made from the generic <paramref name="definition"/>.
    /// </summary>
    private static bool IsGeneric(Type type, Type definition)
    {
        return type.IsGenericType && type.GetGenericTypeDefinition() == definition;
    }

    /// <summary>
    /// Gets the value of the property with the <paramref name="name"/> of the <paramref name="target"/>.
    /// </summary>
    private static object? Get(object target, string name)
    {
        return target.GetType().GetProperty(name)!.GetValue(target);
    }

    /// <summary>
    /// Fills the arrays the pool gives out next with the <paramref name="fill"/>.
    /// </summary>
    private static void Fill(byte fill)
    {
        for (int size = 256; size <= 1 << 16; size *= 2)
        {
            byte[] array = ArrayPool<byte>.Shared.Rent(size);
            array.AsSpan().Fill(fill);
            ArrayPool<byte>.Shared.Return(array);
        }
    }
}
