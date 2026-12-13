using System;
using System.Linq;
using System.Reflection;
using ProtoPacket.Codecs;
using ProtoPacket.Test.Tests.Support;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the refs, the buffers, the mutable refs, the builders and the views with the vectors every language shares.
/// </summary>
public class FormTests
{
    /// <summary>
    /// Gets each vector.
    /// </summary>
    public static TheoryData<string, string, string> Vectors => Support.Vectors.All();

    /// <summary>
    /// Gets the vectors of each type.
    /// </summary>
    public static TheoryData<string, string[]> VectorsByType => Support.Vectors.ByType();

    /// <summary>
    /// Checks that each form of the bytes reads the native value, and encodes to the bytes.
    /// </summary>
    [Theory]
    [MemberData(nameof(Vectors))]
    public void ReadsAndEncodes(string type, string json, string hex)
    {
        _ = json;
        byte[] bytes = Convert.FromHexString(hex);
        SchemaTypes.CallWithRef(typeof(FormTests), nameof(CheckForms), type, bytes);
    }

    /// <summary>
    /// Checks that a change of the bytes makes a ref, a buffer and a mutable ref if, and only if, it decodes.
    /// </summary>
    /// <remarks>
    /// The changes flip each bit, cut the bytes short at each length and add a 0 byte.
    /// </remarks>
    [Theory]
    [MemberData(nameof(Vectors))]
    public void ValidatesLikeDecoding(string type, string json, string hex)
    {
        _ = json;
        byte[] bytes = Convert.FromHexString(hex);
        SchemaTypes.CallWithRef(typeof(FormTests), nameof(CheckChanges), type, bytes);
    }

    /// <summary>
    /// Checks that setting a field of a buffer, or of a mutable ref, to the value of another vector makes the encoding of the native value with the field set.
    /// </summary>
    /// <remarks>
    /// A buffer of a variant is set to the case of the other vector.
    /// </remarks>
    [Theory]
    [MemberData(nameof(VectorsByType))]
    public void SetsFields(string type, string[] hexes)
    {
        byte[][] encodings = [.. hexes.Select(Convert.FromHexString)];
        SchemaTypes.Call(typeof(FormTests), nameof(CheckSetters), type, [encodings]);
    }

    private static void CheckForms<T, TRef, TCodec>(byte[] bytes)
        where T : notnull
        where TRef : notnull
        where TCodec : IRefCodec<T, TRef>
    {
        T native = Packet.Decode<T, TCodec>(bytes);
        Type type = typeof(T);
        object reference = Create(typeof(TRef), new ReadOnlyMemory<byte>(bytes));
        Forms.AssertRef(native, reference, "ref");
        Forms.AssertRef(native, Packet.Ref<T, TRef, TCodec>(bytes), "ref");
        Forms.AssertView(native, reference, "ref");
        Forms.AssertEncodes(reference, bytes);

        Type buf = SchemaTypes.Form(type, "Buf");
        object[] bufs =
        [
            Forms.BufCreator(buf)(bytes),
            buf.GetMethod("From", [type])!.Invoke(null, [native])!,
            buf.GetMethod("From", [typeof(TRef)])!.Invoke(null, [reference])!,
        ];
        foreach (object form in bufs)
        {
            Assert.Equal(native, Forms.Call(form, "Decode"));
            Forms.AssertRef(native, Forms.Call(form, "AsRef"), "buf");
            Forms.AssertView(native, form, "buf");
            Forms.AssertEncodes(form, bytes);
        }

        object builder = SchemaTypes.Form(type, "Builder").GetMethod("From")!.Invoke(null, [native])!;
        Forms.AssertEncodes(builder, bytes);

        if (SchemaTypes.FindForm(type, "Mut") is { } mut)
        {
            byte[] copy = [.. bytes];
            object form = Create(mut, new Memory<byte>(copy));
            Forms.AssertRef(native, Forms.Call(form, "AsRef"), "mut");
            Forms.AssertRef(native, Forms.Call(Forms.Call(bufs[0], "AsMut"), "AsRef"), "mut");
        }
    }

    private static void CheckChanges<T, TRef, TCodec>(byte[] bytes)
        where T : notnull
        where TRef : notnull
        where TCodec : IRefCodec<T, TRef>
    {
        Forms.CreateBuf createBuf = Forms.BufCreator(SchemaTypes.Form(typeof(T), "Buf"));
        Type? mut = SchemaTypes.FindForm(typeof(T), "Mut");
        for (int offset = 0; offset < bytes.Length; offset++)
        {
            for (int bit = 0; bit < 8; bit++)
            {
                byte[] changed = [.. bytes];
                changed[offset] ^= (byte)(1 << bit);
                CheckChange<T, TRef, TCodec>(changed, createBuf, mut);
            }
            CheckChange<T, TRef, TCodec>(bytes[..offset], createBuf, mut);
        }
        CheckChange<T, TRef, TCodec>([.. bytes, 0], createBuf, mut);
    }

    private static void CheckChange<T, TRef, TCodec>(
        byte[] changed, Forms.CreateBuf createBuf, Type? mut)
        where T : notnull
        where TRef : notnull
        where TCodec : IRefCodec<T, TRef>
    {
        T? decoded = default;
        bool decodes = Accepts(() => decoded = Packet.Decode<T, TCodec>(changed));
        object? reference = null;
        string hex = Forms.Hex(changed);
        Assert.True(
            decodes == Accepts(() => reference = Create(typeof(TRef), new ReadOnlyMemory<byte>(changed))),
            $"ref: {hex}");
        Assert.True(decodes == Accepts(() => createBuf(changed)), $"buf: {hex}");
        if (mut is not null)
        {
            Assert.True(decodes == Accepts(() => Create(mut, new Memory<byte>([.. changed]))), $"mut: {hex}");
        }
        if (decodes)
        {
            Forms.AssertRef(decoded, reference, "changed");
        }
    }

    private static void CheckSetters<T, TCodec>(byte[][] encodings)
        where T : notnull
        where TCodec : ICodec<T>
    {
        Type buf = SchemaTypes.Form(typeof(T), "Buf");
        Forms.CreateBuf createBuf = Forms.BufCreator(buf);
        foreach (byte[] first in encodings)
        {
            foreach (byte[] second in encodings)
            {
                if (typeof(T).IsAbstract)
                {
                    CheckCaseSetter<T, TCodec>(buf, createBuf, first, second);
                }
                else
                {
                    CheckFieldSetters<T, TCodec>(buf, createBuf, first, second);
                }
            }
        }
    }

    private static void CheckFieldSetters<T, TCodec>(
        Type buf, Forms.CreateBuf createBuf, byte[] first, byte[] second)
        where T : notnull
        where TCodec : ICodec<T>
    {
        Type type = typeof(T);
        Type reference = SchemaTypes.Form(type, "Ref");
        Type? mut = SchemaTypes.FindForm(type, "Mut");
        T source = Packet.Decode<T, TCodec>(second);
        foreach (MethodInfo setter in buf.GetMethods().Where(IsSetter))
        {
            PropertyInfo property = type.GetProperty(setter.Name["Set".Length..])!;
            object? value = property.GetValue(source);
            T expected = Packet.Decode<T, TCodec>(first);
            property.SetValue(expected, value);
            string hex = Forms.Hex(Packet.Encode<T, TCodec>(expected));

            object form = createBuf(first);
            setter.Invoke(form, [value]);
            byte[] set = (byte[])Forms.Call(form, "Encode");
            Assert.True(hex == Forms.Hex(set), $"{setter.Name}: {Forms.Hex(first)} {Forms.Hex(set)}");
            _ = Create(reference, new ReadOnlyMemory<byte>(set));

            if (mut?.GetMethod(setter.Name) is { } mutSetter)
            {
                byte[] bytes = [.. first];
                object mutable = Create(mut, new Memory<byte>(bytes));
                mutSetter.Invoke(mutable, [value]);
                Assert.True(hex == Forms.Hex(bytes), $"mut {setter.Name}: {Forms.Hex(first)}");
            }
        }
    }

    private static void CheckCaseSetter<T, TCodec>(
        Type buf, Forms.CreateBuf createBuf, byte[] first, byte[] second)
        where T : notnull
        where TCodec : ICodec<T>
    {
        Type caseType = Packet.Decode<T, TCodec>(second).GetType();
        if (caseType.Name == "Unrecognized")
        {
            return;
        }
        T source = Packet.Decode<T, TCodec>(second);
        object?[] args = caseType.GetProperty("Value") is { } value ? [value.GetValue(source)] : [];
        object form = createBuf(first);
        buf.GetMethod($"Set{caseType.Name}")!.Invoke(form, args);
        Assert.Equal(Forms.Hex(second), Forms.Hex((byte[])Forms.Call(form, "Encode")));
    }

    /// <summary>
    /// Checks if the <paramref name="method"/> of a buffer is the setter of a field.
    /// </summary>
    /// <remarks>
    /// A setter of an element or an entry has a parameter more.
    /// </remarks>
    private static bool IsSetter(MethodInfo method)
    {
        return method.DeclaringType == method.ReflectedType
            && method.Name.StartsWith("Set", StringComparison.Ordinal)
            && method.GetParameters().Length == 1;
    }

    /// <summary>
    /// Calls the static <c>Create</c> function of the <paramref name="form"/> type with the <paramref name="bytes"/>.
    /// </summary>
    private static object Create(Type form, object bytes)
    {
        try
        {
            return form.GetMethod("Create")!.Invoke(null, [bytes])!;
        }
        catch (TargetInvocationException exception) when (exception.InnerException is PacketException inner)
        {
            throw inner;
        }
    }

    /// <summary>
    /// Checks if the <paramref name="action"/> runs without a <see cref="PacketException"/>.
    /// </summary>
    private static bool Accepts(Action action)
    {
        try
        {
            action();
            return true;
        }
        catch (PacketException)
        {
            return false;
        }
    }
}
