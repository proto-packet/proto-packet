using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.ExceptionServices;
using ProtoPacket.Codecs;
using ProtoPacket.Test.Enums.Colors;
using ProtoPacket.Test.Enums.Fields;
using ProtoPacket.Test.Messages.Collections_;
using ProtoPacket.Test.Structs.Arrays;
using ProtoPacket.Test.Structs.Empty_;
using ProtoPacket.Test.Structs.Maps;
using ProtoPacket.Test.Structs.Nested;
using ProtoPacket.Test.Structs.Types;
using ProtoPacket.Test.Tests.Support;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the setters of the elements of lists, arrays and sets, and of the entries of maps, and the mutable views.
/// </summary>
public class ElementSetterTests
{
    private static readonly Guid Key = new Guid("0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0");

    /// <summary>
    /// Gets the vectors of each type.
    /// </summary>
    public static TheoryData<string, string[]> VectorsByType => Vectors.ByType();

    /// <summary>
    /// Checks that each element setter of a buffer, or of a mutable ref, sets an element of a vector to an element of another vector, like the native value.
    /// </summary>
    /// <remarks>
    /// An index that isn't of an element is rejected, and leaves the bytes as they are.
    /// </remarks>
    [Theory]
    [MemberData(nameof(VectorsByType))]
    public void SetsElements(string type, string[] hexes)
    {
        byte[][] encodings = [.. hexes.Select(Convert.FromHexString)];
        SchemaTypes.Call(typeof(ElementSetterTests), nameof(CheckElementSetters), type, [encodings]);
    }

    /// <summary>
    /// Checks that each setter of a mutable view sets the native value, the buffer and the mutable ref alike.
    /// </summary>
    [Theory]
    [MemberData(nameof(VectorsByType))]
    public void SetsThroughViewMuts(string type, string[] hexes)
    {
        byte[][] encodings = [.. hexes.Select(Convert.FromHexString)];
        SchemaTypes.Call(typeof(ElementSetterTests), nameof(CheckViewMuts), type, [encodings]);
    }

    [Fact]
    public void SetsArrayElements()
    {
        ArrayFields expected = Arrays();
        expected.One[1] = 9;
        expected.Two[1] = true;
        expected.Three[0] = NewPoint(7, 7);
        expected.Four[1] = [0, 0, 0];

        // an element of an array in the header is set in place by a mut, a view mut and a buf
        byte[] bytes = Arrays().Encode();
        SetArrays(ArrayFieldsMut.Create(bytes));
        Assert.Equal(expected.Encode(), bytes);
        ArrayFields native = Arrays();
        ArrayFieldsBuf buf = ArrayFieldsBuf.From(Arrays());
        SetArrays(native);
        SetArrays(buf);
        Assert.Equal(expected, native);
        Assert.Equal(expected.Encode(), buf.Encode());

        // an element of a list or an array in the tail is set by writing the field again
        buf = ArrayFieldsBuf.From(Arrays());
        buf.SetSixAt(1, [9, 9]);
        buf.SetSevenAt(0, "long text");
        Assert.Throws<ArgumentOutOfRangeException>(() => buf.SetSixAt(2, [0, 0]));
        Assert.Throws<ArgumentOutOfRangeException>(() => buf.SetSevenAt(-1, ""));
        expected = Arrays();
        expected.Six[1] = [9, 9];
        expected.Seven[0] = "long text";
        Assert.Equal(expected.Encode(), buf.Encode());
        _ = ArrayFieldsBuf.Create(buf.Bytes.Span);
    }

    [Fact]
    public void SetsOptionalElements()
    {
        // an absent array has no elements in any form
        IArrayFieldsViewMut native = Arrays();
        Assert.Throws<ArgumentOutOfRangeException>(() => native.SetFiveAt(0, 1));
        byte[] bytes = Arrays().Encode();
        ArrayFieldsMut encoded = ArrayFieldsMut.Create(bytes);
        Assert.Throws<ArgumentOutOfRangeException>(() => encoded.SetFiveAt(0, 1));
        ArrayFieldsBuf buf = ArrayFieldsBuf.From(Arrays());
        Assert.Throws<ArgumentOutOfRangeException>(() => buf.SetFiveAt(0, 1));
        Assert.Throws<ArgumentOutOfRangeException>(() => buf.SetEightAt(0, [1]));
        Assert.Equal(Arrays().Encode(), buf.Encode());
        Assert.Equal(Arrays().Encode(), bytes);

        // an element of a present array is set in every form
        ArrayFields expected = PresentArrays();
        expected.Five![1] = 9;
        expected.Eight![0] = [7, 7];
        buf = ArrayFieldsBuf.From(PresentArrays());
        buf.SetFiveAt(1, 9);
        buf.SetEightAt(0, [7, 7]);
        Assert.Equal(expected.Encode(), buf.Encode());
        native = PresentArrays();
        native.SetFiveAt(1, 9);
        Assert.Throws<ArgumentOutOfRangeException>(() => native.SetFiveAt(4, 9));
        Assert.Equal([1, 9, 3, 4], ((ArrayFields)native).Five);

        // an absent map gets its first entry, and a key is never removed from it
        MapFieldsBuf maps = MapFieldsBuf.From(EmptyMaps());
        Assert.False(maps.RemoveSixEntry(Key));
        Assert.Equal(EmptyMaps().Encode(), maps.Encode());
        maps.SetSixEntry(Key, [1, 2]);
        MapFields expectedMaps = EmptyMaps();
        expectedMaps.Six = new SortedDictionary<Guid, float[]> { [Key] = [1, 2] };
        Assert.Equal(expectedMaps.Encode(), maps.Encode());
        _ = MapFieldsBuf.Create(maps.Bytes.Span);
    }

    [Fact]
    public void SetsMapEntries()
    {
        MapFields native = EmptyMaps();
        native.One = new SortedDictionary<uint, ulong> { [1] = 10, [3] = 30 };
        native.Two = new SortedDictionary<string, string> { ["b"] = "x" };
        native.Seven = new SortedDictionary<uint, Empty> { [4] = new Empty() };
        MapFieldsBuf buf = MapFieldsBuf.From(native);
        MapFields expected = MapFields.Decode(native.Encode());

        // a key is added in order, and a key that is there gets the new value
        foreach ((uint key, ulong value) in new[] { (2u, 20ul), (3u, 33ul), (0u, 0ul), (9u, ulong.MaxValue) })
        {
            buf.SetOneEntry(key, value);
            expected.One[key] = value;
        }
        buf.SetTwoEntry("a", "y");
        expected.Two["a"] = "y";
        SpecialTypes special = new SpecialTypes { One = Key, Two = "v" };
        buf.SetThreeEntry(NewPoint(1, 2), special);
        expected.Three[NewPoint(1, 2)] = special;
        buf.SetSevenEntry(2, new Empty());
        expected.Seven[2] = new Empty();
        Assert.Equal(expected.Encode(), buf.Encode());

        // a removed key is gone, and a key that isn't there changes nothing
        Assert.True(buf.RemoveOneEntry(1));
        expected.One.Remove(1);
        Assert.False(buf.RemoveOneEntry(5));
        foreach (string key in new[] { "a", "b" })
        {
            Assert.True(buf.RemoveTwoEntry(key), key);
            expected.Two.Remove(key);
        }
        Assert.Equal(expected.Encode(), buf.Encode());
        _ = MapFieldsBuf.Create(buf.Bytes.Span);
    }

    [Fact]
    public void SetsMessageElements()
    {
        CollectionsBuf buf = CollectionsBuf.From(new Collections());

        // an absent field has no elements, and an absent map gets its first entry
        Assert.Throws<ArgumentOutOfRangeException>(() => buf.SetOneAt(0, 1));
        Assert.Throws<ArgumentOutOfRangeException>(() => buf.SetFourAt(0, 1));
        buf.SetSevenEntry("k", 5);

        buf.SetOne([1, 2, 3]);
        buf.SetOneAt(2, 9);
        buf.SetTwo(["a", "b"]);
        buf.SetTwoAt(0, "long");
        buf.SetThree([new Entry()]);
        Entry entry = new Entry { Key = "e", Value = 4 };
        buf.SetThreeAt(0, entry);
        buf.SetFour([1, 2, 3]);
        buf.SetFourAt(1, 7);
        Collections expected = new Collections
        {
            One = [1, 2, 9],
            Two = ["long", "b"],
            Three = [entry],
            Four = [1, 7, 3],
            Seven = new SortedDictionary<string, uint> { ["k"] = 5 },
        };
        Assert.Equal(expected, buf.Decode());
        Assert.Equal(expected.Encode(), buf.Encode());

        // removing the last entry leaves an empty map
        Assert.True(buf.RemoveSevenEntry("k"));
        expected.Seven = new SortedDictionary<string, uint>();
        Assert.Equal(expected, buf.Decode());
        _ = CollectionsBuf.Create(buf.Bytes.Span);
    }

    [Fact]
    public void SetsFieldsThroughViewMuts()
    {
        // a field in the header is set in place, in each form alike
        Point point = NewPoint(1, 2);
        PointBuf pointBuf = PointBuf.From(point);
        byte[] bytes = point.Encode();
        SetPoint(point);
        SetPoint(pointBuf);
        SetPoint(PointMut.Create(bytes));
        Assert.Equal(NewPoint(7, 8), point);
        Assert.Equal(NewPoint(7, 8), pointBuf.Decode());
        Assert.Equal(NewPoint(7, 8).Encode(), bytes);

        // a struct field and an optional one, and enum fields
        StructFields fields = NewStructFields();
        StructFieldsBuf fieldsBuf = StructFieldsBuf.From(fields);
        bytes = fields.Encode();
        SetStructFields(fields);
        SetStructFields(fieldsBuf);
        SetStructFields(StructFieldsMut.Create(bytes));
        StructFields expected = NewStructFields();
        expected.One = NewPoint(5, 6);
        expected.Two = NewPoint(7, 8);
        Assert.Equal(expected, fields);
        Assert.Equal(expected, fieldsBuf.Decode());
        Assert.Equal(expected.Encode(), bytes);

        EnumFields enums = NewEnumFields();
        EnumFieldsBuf enumsBuf = EnumFieldsBuf.From(enums);
        bytes = enums.Encode();
        SetEnumFields(enums);
        SetEnumFields(enumsBuf);
        SetEnumFields(EnumFieldsMut.Create(bytes));
        EnumFields expectedEnums = NewEnumFields();
        expectedEnums.One = Color.Blue;
        expectedEnums.Two = null;
        expectedEnums.Four = Level.Max;
        Assert.Equal(expectedEnums, enums);
        Assert.Equal(expectedEnums, enumsBuf.Decode());
        Assert.Equal(expectedEnums.Encode(), bytes);
    }

    private static void CheckElementSetters<T, TCodec>(byte[][] encodings)
        where T : notnull
        where TCodec : ICodec<T>
    {
        Type buf = SchemaTypes.Form(typeof(T), "Buf");
        Forms.CreateBuf createBuf = Forms.BufCreator(buf);
        Type? mut = SchemaTypes.FindForm(typeof(T), "Mut");
        foreach (MethodInfo setter in buf.GetMethods().Where(method => method.DeclaringType == buf))
        {
            int count = setter.GetParameters().Length;
            string name = setter.Name;
            foreach (byte[] first in encodings)
            {
                foreach (byte[] second in encodings)
                {
                    if (count == 2 && name.StartsWith("Set", StringComparison.Ordinal) && name.EndsWith("At", StringComparison.Ordinal))
                    {
                        MethodInfo? mutSetter = mut?.GetMethod(name, [.. setter.GetParameters().Select(param => param.ParameterType)]);
                        CheckElement<T, TCodec>(setter, mutSetter, createBuf, first, second);
                    }
                    else if (name.EndsWith("Element", StringComparison.Ordinal))
                    {
                        CheckSetElement<T, TCodec>(setter, createBuf, first, second);
                    }
                    else if (name.EndsWith("Entry", StringComparison.Ordinal))
                    {
                        CheckEntry<T, TCodec>(setter, createBuf, first, second);
                    }
                }
            }
        }
    }

    /// <summary>
    /// Checks the setter of an element of a list or an array at each index of the <paramref name="first"/> vector.
    /// </summary>
    private static void CheckElement<T, TCodec>(
        MethodInfo setter, MethodInfo? mutSetter, Forms.CreateBuf createBuf, byte[] first, byte[] second)
        where T : notnull
        where TCodec : ICodec<T>
    {
        PropertyInfo property = typeof(T).GetProperty(setter.Name[3..^2])!;
        IList? source = (IList?)property.GetValue(Packet.Decode<T, TCodec>(second));
        int count = ((IList?)property.GetValue(Packet.Decode<T, TCodec>(first)))?.Count ?? 0;
        if (source is null || source.Count == 0)
        {
            return;
        }
        for (int index = 0; index < count; index++)
        {
            object? element = source[index % source.Count];
            T expected = Packet.Decode<T, TCodec>(first);
            ((IList)property.GetValue(expected)!)[index] = element;
            _ = AssertSets<T, TCodec>(expected, setter, createBuf, first, [index, element]);
            if (mutSetter is not null)
            {
                AssertMutSets<T, TCodec>(expected, mutSetter, first, [index, element]);
            }
        }
        foreach (int index in new[] { -1, count })
        {
            object form = createBuf(first);
            Assert.Throws<ArgumentOutOfRangeException>(() => Invoke(setter, form, [index, source[0]]));
            Assert.Equal(Forms.Hex(first), Forms.Hex((byte[])Forms.Call(form, "Encode")));
        }
    }

    /// <summary>
    /// Checks the adder or the remover of an element of a set with each element of both vectors.
    /// </summary>
    private static void CheckSetElement<T, TCodec>(
        MethodInfo setter, Forms.CreateBuf createBuf, byte[] first, byte[] second)
        where T : notnull
        where TCodec : ICodec<T>
    {
        bool isAdder = setter.Name.StartsWith("Add", StringComparison.Ordinal);
        string name = isAdder ? setter.Name["Add".Length..^"Element".Length] : setter.Name["Remove".Length..^"Element".Length];
        PropertyInfo property = typeof(T).GetProperty(name)!;
        IEnumerable? source = (IEnumerable?)property.GetValue(Packet.Decode<T, TCodec>(second));
        IEnumerable? target = (IEnumerable?)property.GetValue(Packet.Decode<T, TCodec>(first));
        foreach (object? element in Items(source).Concat(Items(target)))
        {
            T expected = Packet.Decode<T, TCodec>(first);
            object? set = property.GetValue(expected);
            if (set is null && isAdder)
            {
                set = Like(property, source!);
                property.SetValue(expected, set);
            }
            bool isChanged = set is not null
                && (bool)set.GetType().GetMethod(isAdder ? "Add" : "Remove")!.Invoke(set, [element])!;
            Assert.Equal(isChanged, AssertSets<T, TCodec>(expected, setter, createBuf, first, [element]));
        }
    }

    /// <summary>
    /// Checks the setter or the remover of an entry of a map with each entry of the <paramref name="second"/> vector, and each key of both vectors.
    /// </summary>
    private static void CheckEntry<T, TCodec>(
        MethodInfo setter, Forms.CreateBuf createBuf, byte[] first, byte[] second)
        where T : notnull
        where TCodec : ICodec<T>
    {
        bool isSetter = setter.Name.StartsWith("Set", StringComparison.Ordinal);
        string name = isSetter ? setter.Name["Set".Length..^"Entry".Length] : setter.Name["Remove".Length..^"Entry".Length];
        PropertyInfo property = typeof(T).GetProperty(name)!;
        IDictionary? source = (IDictionary?)property.GetValue(Packet.Decode<T, TCodec>(second));
        IDictionary? target = (IDictionary?)property.GetValue(Packet.Decode<T, TCodec>(first));
        if (isSetter)
        {
            foreach (DictionaryEntry entry in source ?? new Hashtable())
            {
                T expected = Packet.Decode<T, TCodec>(first);
                IDictionary map = (IDictionary?)property.GetValue(expected) ?? (IDictionary)Like(property, source!);
                property.SetValue(expected, map);
                map[entry.Key] = entry.Value;
                _ = AssertSets<T, TCodec>(expected, setter, createBuf, first, [entry.Key, entry.Value]);
            }
            return;
        }
        foreach (object? key in Items(source?.Keys).Concat(Items(target?.Keys)))
        {
            T expected = Packet.Decode<T, TCodec>(first);
            IDictionary? map = (IDictionary?)property.GetValue(expected);
            bool isChanged = map is not null && map.Contains(key!);
            map?.Remove(key!);
            Assert.Equal(isChanged, AssertSets<T, TCodec>(expected, setter, createBuf, first, [key]));
        }
    }

    private static void CheckViewMuts<T, TCodec>(byte[][] encodings)
        where T : notnull
        where TCodec : ICodec<T>
    {
        Type type = typeof(T);
        if (type.Assembly.GetType($"{type.Namespace}.I{type.Name}ViewMut") is not { } view)
        {
            return;
        }
        Forms.CreateBuf createBuf = Forms.BufCreator(SchemaTypes.Form(type, "Buf"));
        Type mut = SchemaTypes.Form(type, "Mut");
        foreach (MethodInfo setter in view.GetMethods())
        {
            if (setter.Name == "AsView")
            {
                continue;
            }
            bool isElement = setter.GetParameters().Length == 2;
            PropertyInfo property = type.GetProperty(isElement ? setter.Name[3..^2] : setter.Name[3..])!;
            foreach (byte[] first in encodings)
            {
                foreach (byte[] second in encodings)
                {
                    object? value = property.GetValue(Packet.Decode<T, TCodec>(second));
                    if (!isElement)
                    {
                        T expected = Packet.Decode<T, TCodec>(first);
                        property.SetValue(expected, value);
                        AssertViewMutSets<T, TCodec>(expected, setter, createBuf, mut, first, [value]);
                        continue;
                    }
                    IList? source = (IList?)value;
                    int count = ((IList?)property.GetValue(Packet.Decode<T, TCodec>(first)))?.Count ?? 0;
                    for (int index = 0; source is { Count: > 0 } && index < count; index++)
                    {
                        object? element = source[index % source.Count];
                        T expected = Packet.Decode<T, TCodec>(first);
                        ((IList)property.GetValue(expected)!)[index] = element;
                        AssertViewMutSets<T, TCodec>(expected, setter, createBuf, mut, first, [index, element]);
                    }
                    object? any = source is { Count: > 0 } ? source[0] : null;
                    AssertViewMutRejects<T, TCodec>(setter, createBuf, mut, first, [count, any]);
                }
            }
        }
    }

    /// <summary>
    /// Checks that calling the <paramref name="setter"/> of a buffer of the <paramref name="bytes"/> with the <paramref name="args"/> makes the encoding of the <paramref name="expected"/> value.
    /// </summary>
    /// <returns>The result of the setter.</returns>
    private static object? AssertSets<T, TCodec>(
        T expected, MethodInfo setter, Forms.CreateBuf createBuf, byte[] bytes, object?[] args)
        where T : notnull
        where TCodec : ICodec<T>
    {
        string hex = Forms.Hex(Packet.Encode<T, TCodec>(expected));
        object form = createBuf(bytes);
        object? result = Invoke(setter, form, args);
        byte[] set = (byte[])Forms.Call(form, "Encode");
        Assert.True(hex == Forms.Hex(set), $"{setter.Name}: {Forms.Hex(bytes)} {Forms.Hex(set)}");
        _ = createBuf(set);
        return result;
    }

    /// <summary>
    /// Checks that calling the <paramref name="setter"/> of a mutable ref of a copy of the <paramref name="bytes"/> with the <paramref name="args"/> makes the encoding of the <paramref name="expected"/> value.
    /// </summary>
    private static void AssertMutSets<T, TCodec>(T expected, MethodInfo setter, byte[] bytes, object?[] args)
        where T : notnull
        where TCodec : ICodec<T>
    {
        byte[] copy = [.. bytes];
        _ = Invoke(setter, CreateMut(setter.DeclaringType!, copy), args);
        Assert.True(
            Forms.Hex(Packet.Encode<T, TCodec>(expected)) == Forms.Hex(copy),
            $"mut {setter.Name}: {Forms.Hex(bytes)}");
    }

    /// <summary>
    /// Checks that calling the <paramref name="setter"/> of the mutable view of each form of the <paramref name="bytes"/> makes the encoding of the <paramref name="expected"/> value.
    /// </summary>
    private static void AssertViewMutSets<T, TCodec>(
        T expected, MethodInfo setter, Forms.CreateBuf createBuf, Type mut, byte[] bytes, object?[] args)
        where T : notnull
        where TCodec : ICodec<T>
    {
        string hex = Forms.Hex(Packet.Encode<T, TCodec>(expected));
        string message = $"{setter.Name}: {Forms.Hex(bytes)}";
        T native = Packet.Decode<T, TCodec>(bytes);
        _ = Invoke(setter, native, args);
        Assert.True(hex == Forms.Hex(Packet.Encode<T, TCodec>(native)), $"native {message}");
        object buf = createBuf(bytes);
        _ = Invoke(setter, buf, args);
        Assert.True(hex == Forms.Hex((byte[])Forms.Call(buf, "Encode")), $"buf {message}");
        byte[] copy = [.. bytes];
        _ = Invoke(setter, CreateMut(mut, copy), args);
        Assert.True(hex == Forms.Hex(copy), $"mut {message}");
    }

    /// <summary>
    /// Checks that calling the <paramref name="setter"/> of the mutable view of each form of the <paramref name="bytes"/> is rejected, and changes nothing.
    /// </summary>
    private static void AssertViewMutRejects<T, TCodec>(
        MethodInfo setter, Forms.CreateBuf createBuf, Type mut, byte[] bytes, object?[] args)
        where T : notnull
        where TCodec : ICodec<T>
    {
        string hex = Forms.Hex(bytes);
        T native = Packet.Decode<T, TCodec>(bytes);
        object buf = createBuf(bytes);
        byte[] copy = [.. bytes];
        foreach (object form in new[] { native, buf, CreateMut(mut, copy) })
        {
            Assert.Throws<ArgumentOutOfRangeException>(() => Invoke(setter, form, args));
        }
        Assert.Equal(hex, Forms.Hex(Packet.Encode<T, TCodec>(native)));
        Assert.Equal(hex, Forms.Hex((byte[])Forms.Call(buf, "Encode")));
        Assert.Equal(hex, Forms.Hex(copy));
    }

    /// <summary>
    /// Calls the <paramref name="method"/> of the <paramref name="target"/>, and throws what it throws.
    /// </summary>
    private static object? Invoke(MethodInfo method, object target, object?[] args)
    {
        try
        {
            return method.Invoke(target, args);
        }
        catch (TargetInvocationException exception) when (exception.InnerException is not null)
        {
            ExceptionDispatchInfo.Throw(exception.InnerException);
            throw;
        }
    }

    /// <summary>
    /// Creates the mutable ref of the <paramref name="mut"/> type over the <paramref name="bytes"/>.
    /// </summary>
    private static object CreateMut(Type mut, byte[] bytes)
    {
        return mut.GetMethod("Create")!.Invoke(null, [new Memory<byte>(bytes)])!;
    }

    /// <summary>
    /// Gets the items of the <paramref name="collection"/>, or none if it is absent.
    /// </summary>
    private static IEnumerable<object?> Items(IEnumerable? collection)
    {
        return collection?.Cast<object?>() ?? [];
    }

    /// <summary>
    /// Creates an empty collection of the type of the <paramref name="property"/>, with the comparer of the <paramref name="like"/> collection.
    /// </summary>
    private static object Like(PropertyInfo property, object like)
    {
        object comparer = like.GetType().GetProperty("Comparer")!.GetValue(like)!;
        return Activator.CreateInstance(property.PropertyType, comparer)!;
    }

    /// <summary>
    /// Sets the elements of the arrays of the header of the <paramref name="view"/>, and one past the last.
    /// </summary>
    private static void SetArrays<TView>(TView view)
        where TView : IArrayFieldsViewMut
    {
        view.SetOneAt(1, 9);
        view.SetTwoAt(1, true);
        view.SetThreeAt(0, NewPoint(7, 7));
        view.SetFourAt(1, [0, 0, 0]);
        Assert.Throws<ArgumentOutOfRangeException>(() => view.SetTwoAt(2, true));
    }

    /// <summary>
    /// Sets the fields of the <paramref name="view"/> of a point.
    /// </summary>
    private static void SetPoint<TView>(TView view)
        where TView : IPointViewMut
    {
        view.SetX(7);
        view.SetY(8);
    }

    /// <summary>
    /// Sets the fields of the header of the <paramref name="view"/> of struct fields.
    /// </summary>
    private static void SetStructFields<TView>(TView view)
        where TView : IStructFieldsViewMut
    {
        view.SetOne(NewPoint(5, 6));
        view.SetTwo(NewPoint(7, 8));
    }

    /// <summary>
    /// Sets the fields of the header of the <paramref name="view"/> of enum fields.
    /// </summary>
    private static void SetEnumFields<TView>(TView view)
        where TView : IEnumFieldsViewMut
    {
        view.SetOne(Color.Blue);
        view.SetTwo(null);
        view.SetFour(Level.Max);
    }

    /// <summary>
    /// Creates the point of the <paramref name="x"/> and the <paramref name="y"/> coordinates.
    /// </summary>
    private static Point NewPoint(uint x, uint y)
    {
        return new Point { X = x, Y = y };
    }

    /// <summary>
    /// Creates the array fields the tests set the elements of, without the optional arrays.
    /// </summary>
    private static ArrayFields Arrays()
    {
        return new ArrayFields
        {
            One = [1, 2, 3],
            Two = [true, false],
            Three = [NewPoint(1, 2), NewPoint(3, 4)],
            Four = [[1, 2, 3], [4, 5, 6]],
            Six = [[1, 2], [3, 4]],
            Seven = ["a", "bc"],
        };
    }

    /// <summary>
    /// Creates the array fields the tests set the elements of, with the optional arrays.
    /// </summary>
    private static ArrayFields PresentArrays()
    {
        ArrayFields value = Arrays();
        value.Five = [1, 2, 3, 4];
        value.Eight = [[1], [2]];
        return value;
    }

    /// <summary>
    /// Creates the map fields without entries, without the optional map.
    /// </summary>
    private static MapFields EmptyMaps()
    {
        return new MapFields
        {
            One = [],
            Two = [],
            Three = [],
            Four = MapCodec<byte[], List<string>, BytesCodec, ListCodec<string, StringCodec>>.Create(),
            Five = [],
            Seven = [],
        };
    }

    /// <summary>
    /// Creates the struct fields the tests set, without the optional fields.
    /// </summary>
    private static StructFields NewStructFields()
    {
        return new StructFields
        {
            One = NewPoint(1, 2),
            Three = new SpecialTypes { One = Key, Two = "t" },
        };
    }

    /// <summary>
    /// Creates the enum fields the tests set.
    /// </summary>
    private static EnumFields NewEnumFields()
    {
        return new EnumFields { One = Color.Red, Two = Color.Green, Three = 3, Four = Level.Low };
    }
}
