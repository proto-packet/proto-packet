using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using ProtoPacket.Codecs;
using ProtoPacket.Test.Tests.Support;
using Xunit;

namespace ProtoPacket.Fuzz;

/// <summary>
/// The <c>setters</c> target: each function that changes a form of a value, with the fields of another encoding.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A value is the length of the first encoding, an index, the first encoding, then the second.</item>
/// <item>A form starts as the first encoding, and its fields are changed to the ones of the second.</item>
/// <item>A change must leave the encoding of the native value with the same change, which every getter reads.</item>
/// <item>A change that is undone or that fails must leave the bytes as they were.</item>
/// <item>A field of a message is got and removed by a tag number of each encoding.</item>
/// <item>The forms are the buffer, the mutable ref and the native value through its mutable view.</item>
/// </list>
/// </remarks>
internal static class SettersTarget
{
    private const BindingFlags Throwing = BindingFlags.DoNotWrapExceptions;

    /// <summary>
    /// A check of a function that changes a form.
    /// </summary>
    private delegate void Check<T, TRef, TCodec>(Changed<T, TRef, TCodec> form, T from, T to, int index)
        where T : notnull
        where TCodec : IRefCodec<T, TRef>;

    /// <summary>
    /// Gets the check of each type.
    /// </summary>
    public static Dictionary<string, Action<byte[]>> Checks()
    {
        BindingFlags flags = BindingFlags.NonPublic | BindingFlags.Static;
        return Target.Checks(typeof(SettersTarget).GetMethod(nameof(CheckType), flags)!);
    }

    private static void CheckType<T, TRef, TCodec>(byte[] value)
        where T : notnull
        where TCodec : IRefCodec<T, TRef>
    {
        if (value.Length < 2)
        {
            return;
        }
        int index = value[1];
        int end = 2 + Math.Min(value[0], value.Length - 2);
        byte[] first = value[2..end];
        byte[] second = value[end..];
        T from;
        T to;
        try
        {
            from = Packet.Decode<T, TCodec>(first);
            to = Packet.Decode<T, TCodec>(second);
        }
        catch (PacketException)
        {
            return;
        }
        if (typeof(T).IsAbstract)
        {
            CheckCases(Setters<T, TRef, TCodec>.CreateBuf, first, second, from, to);
            return;
        }
        foreach (Form<T, TRef, TCodec> form in Setters<T, TRef, TCodec>.All)
        {
            foreach (Check<T, TRef, TCodec> check in form.Checks)
            {
                check(form.Create(first), from, to, index);
            }
        }
    }

    /// <summary>
    /// Checks the setters of the cases of the <paramref name="from"/> and the <paramref name="to"/> variants.
    /// </summary>
    private static void CheckCases<T>(Forms.CreateBuf create, byte[] first, byte[] second, T from, T to)
        where T : notnull
    {
        object buf = create(first);
        foreach ((T value, byte[] expected) in new[] { (from, first), (to, second), (from, first) })
        {
            // an unknown case has no setter
            if (buf.GetType().GetMethod($"Set{value.GetType().Name}") is not { } setter)
            {
                continue;
            }
            object?[] args = setter.GetParameters().Length == 0
                ? []
                : [value.GetType().GetProperty("Value")!.GetValue(value)];
            setter.Invoke(buf, Throwing, null, args, null);
            Assert.Equal(Forms.Hex(expected), Forms.Hex((byte[])Forms.Call(buf, "Encode")));
            Forms.AssertView(value, buf, setter.Name);
        }
    }

    /// <summary>
    /// Finds the check of a <paramref name="method"/> of a form, or <c>null</c> if it isn't one that changes a field.
    /// </summary>
    /// <remarks>
    /// A function that removes an entry or an element is checked with the one that adds it.
    /// </remarks>
    private static Check<T, TRef, TCodec>? FindCheck<T, TRef, TCodec>(MethodInfo method)
        where T : notnull
        where TCodec : IRefCodec<T, TRef>
    {
        string name = method.Name;
        int count = method.GetParameters().Length;
        if (count == 1 && Inner(name, "Add", "Element") is { } member)
        {
            MethodInfo remove = method.DeclaringType!.GetMethod($"Remove{member}Element")!;
            return (form, from, to, index) => CheckMember(form, method, remove, Property<T>(member), to, index);
        }
        if (count == 2 && Inner(name, "Set", "Entry") is { } entry)
        {
            MethodInfo remove = method.DeclaringType!.GetMethod($"Remove{entry}Entry")!;
            return (form, from, to, index) => CheckEntry(form, method, remove, Property<T>(entry), to, index);
        }
        if (count == 2 && Inner(name, "Set", "At") is { } element)
        {
            return (form, from, to, index) => CheckElement(form, method, Property<T>(element), to, index);
        }
        if (count == 1 && Inner(name, "Set", "") is { } field)
        {
            return (form, from, to, index) => CheckField(form, method, Property<T>(field), from, to);
        }
        if (name == nameof(IMessage.RemoveField))
        {
            return (form, from, to, index) => CheckRemoval(form, method, from, to, index);
        }
        if (name == nameof(IMessage.RemoveUnknownFields))
        {
            return (form, from, to, index) => CheckUnknownRemoval(form, method);
        }
        return null;
    }

    /// <summary>
    /// Checks the <paramref name="setter"/> of a field.
    /// </summary>
    private static void CheckField<T, TRef, TCodec>(
        Changed<T, TRef, TCodec> form, MethodInfo setter, PropertyInfo property, T from, T to)
        where T : notnull
        where TCodec : IRefCodec<T, TRef>
    {
        foreach (T source in new[] { to, from })
        {
            object? value = property.GetValue(source);
            property.SetValue(form.Native, value);
            form.Change(setter, null, value);
        }
        form.AssertUndone(setter);
    }

    /// <summary>
    /// Checks the <paramref name="setter"/> of an element of a list or an array field.
    /// </summary>
    private static void CheckElement<T, TRef, TCodec>(
        Changed<T, TRef, TCodec> form, MethodInfo setter, PropertyInfo property, T to, int index)
        where T : notnull
        where TCodec : IRefCodec<T, TRef>
    {
        if (property.GetValue(to) is not IList { Count: > 0 } source)
        {
            return;
        }
        object? element = source[index % source.Count];
        if (property.GetValue(form.Native) is IList elements && index < elements.Count)
        {
            object? old = elements[index];
            foreach (object? value in new[] { element, old })
            {
                elements[index] = value;
                form.Change(setter, null, index, value);
            }
        }
        else
        {
            Assert.Throws<ArgumentOutOfRangeException>(() => form.Call(setter, index, element));
        }
        form.AssertUndone(setter);
    }

    /// <summary>
    /// Checks the <paramref name="setter"/> of an entry of a map field, and the function that removes it.
    /// </summary>
    private static void CheckEntry<T, TRef, TCodec>(
        Changed<T, TRef, TCodec> form, MethodInfo setter, MethodInfo remove, PropertyInfo property, T to, int index)
        where T : notnull
        where TCodec : IRefCodec<T, TRef>
    {
        if (property.GetValue(to) is not IDictionary { Count: > 0 } source)
        {
            return;
        }
        object key = source.Keys.Cast<object>().ElementAt(index % source.Count);
        bool isAbsent = property.GetValue(form.Native) is null;
        IDictionary map = (IDictionary)Collection(property, form.Native, source);
        bool isOld = map.Contains(key);
        object? old = isOld ? map[key] : null;
        map[key] = source[key];
        form.Change(setter, null, key, source[key]);
        map.Remove(key);
        form.Change(remove, true, key);
        form.Change(remove, false, key);
        if (isOld)
        {
            map[key] = old;
            form.Change(setter, null, key, old);
        }
        // an entry that is removed from a map that was absent leaves an empty map
        if (!isAbsent)
        {
            form.AssertUndone(setter);
        }
    }

    /// <summary>
    /// Checks the function that adds an element to a set field, and the function that removes it.
    /// </summary>
    private static void CheckMember<T, TRef, TCodec>(
        Changed<T, TRef, TCodec> form, MethodInfo add, MethodInfo remove, PropertyInfo property, T to, int index)
        where T : notnull
        where TCodec : IRefCodec<T, TRef>
    {
        if (property.GetValue(to) is not ICollection { Count: > 0 } source)
        {
            return;
        }
        object? member = source.Cast<object?>().ElementAt(index % source.Count);
        bool isAbsent = property.GetValue(form.Native) is null;
        object set = Collection(property, form.Native, source);
        bool isNew = (bool)set.GetType().GetMethod("Add")!.Invoke(set, [member])!;
        form.Change(add, isNew, member);
        set.GetType().GetMethod("Remove")!.Invoke(set, [member]);
        form.Change(remove, true, member);
        form.Change(remove, false, member);
        if (!isNew)
        {
            set.GetType().GetMethod("Add")!.Invoke(set, [member]);
            form.Change(add, true, member);
        }
        // an element that is removed from a set that was absent leaves an empty set
        if (!isAbsent)
        {
            form.AssertUndone(add);
        }
    }

    /// <summary>
    /// Checks the function that removes a field of a message by its tag number, and the function that gets it.
    /// </summary>
    private static void CheckRemoval<T, TRef, TCodec>(
        Changed<T, TRef, TCodec> form, MethodInfo remove, T from, T to, int index)
        where T : notnull
        where TCodec : IRefCodec<T, TRef>
    {
        MethodInfo get = remove.DeclaringType!.GetMethod(nameof(IMessage.GetField))!;
        IMessage native = (IMessage)form.Native;
        foreach (T source in new[] { from, to })
        {
            List<ushort> tags = TagNumbers<T, TCodec>(source);
            ushort tag = tags.Count > 0 ? tags[index % tags.Count] : (ushort)0;
            bool isPresent = TagNumbers<T, TCodec>(form.Native).Contains(tag);
            object? value = native.GetField(tag);
            Assert.Equal(isPresent, value is not null);
            Forms.AssertRef(value, form.Call(get, tag), get.Name);
            Assert.Equal(isPresent, native.RemoveField(tag));
            form.Change(remove, isPresent, tag);
            Assert.DoesNotContain(tag, TagNumbers<T, TCodec>(form.Native));
        }
    }

    /// <summary>
    /// Checks the function that removes the unknown fields of a message.
    /// </summary>
    private static void CheckUnknownRemoval<T, TRef, TCodec>(Changed<T, TRef, TCodec> form, MethodInfo remove)
        where T : notnull
        where TCodec : IRefCodec<T, TRef>
    {
        ((IMessage)form.Native).RemoveUnknownFields();
        form.Change(remove, null);
    }

    /// <summary>
    /// Gets the tag number of each field that the <paramref name="message"/> has.
    /// </summary>
    private static List<ushort> TagNumbers<T, TCodec>(T message)
        where TCodec : ICodec<T>
    {
        List<ushort> tags = [];
        MessageReader reader = new MessageReader(Packet.Encode<T, TCodec>(message));
        while (reader.Next(out ushort tag, out _))
        {
            tags.Add(tag);
        }
        return tags;
    }

    /// <summary>
    /// Gets the collection of the <paramref name="property"/>, which is set to an empty one if it is absent.
    /// </summary>
    /// <remarks>
    /// An empty one has the comparer of the <paramref name="like"/> collection.
    /// </remarks>
    private static object Collection(PropertyInfo property, object native, object like)
    {
        if (property.GetValue(native) is { } present)
        {
            return present;
        }
        object? comparer = like.GetType().GetProperty("Comparer")!.GetValue(like);
        object empty = Activator.CreateInstance(like.GetType(), comparer)!;
        property.SetValue(native, empty);
        return empty;
    }

    /// <summary>
    /// Gets the text of the <paramref name="name"/> between the <paramref name="prefix"/> and the <paramref name="suffix"/>, or <c>null</c> without them.
    /// </summary>
    private static string? Inner(string name, string prefix, string suffix)
    {
        bool isInner = name.Length > prefix.Length + suffix.Length
            && name.StartsWith(prefix, StringComparison.Ordinal)
            && name.EndsWith(suffix, StringComparison.Ordinal);
        return isInner ? name[prefix.Length..^suffix.Length] : null;
    }

    /// <summary>
    /// Gets the native property of the field with the <paramref name="name"/>.
    /// </summary>
    private static PropertyInfo Property<T>(string name)
    {
        return typeof(T).GetProperty(name) ?? throw new InvalidOperationException($"{typeof(T)} has no {name}");
    }

    /// <summary>
    /// A form of a value, beside the native value with the same changes.
    /// </summary>
    /// <param name="form">The form, which its functions change.</param>
    /// <param name="encode">Gets the encoding of the form.</param>
    /// <param name="first">The encoding the form starts as.</param>
    private sealed class Changed<T, TRef, TCodec>(object form, Func<byte[]> encode, byte[] first)
        where T : notnull
        where TCodec : IRefCodec<T, TRef>
    {
        /// <summary>
        /// Gets the native value.
        /// </summary>
        public T Native { get; } = Packet.Decode<T, TCodec>(first);

        /// <summary>
        /// Calls the <paramref name="method"/> of the form, and throws what it throws.
        /// </summary>
        public object? Call(MethodInfo method, params object?[] args)
        {
            return method.Invoke(form, Throwing, null, args, null);
        }

        /// <summary>
        /// Calls the <paramref name="method"/> of the form, which must get the <paramref name="result"/> and change it like the native value.
        /// </summary>
        public void Change(MethodInfo method, object? result, params object?[] args)
        {
            Assert.Equal(result, Call(method, args));
            AssertBytes(Packet.Encode<T, TCodec>(Native), encode(), method);
            // the mutable ref is the only struct, and its getters are in its view
            Forms.AssertView(Native, form is ValueType ? Forms.Call(form, "AsView") : form, method.Name);
        }

        /// <summary>
        /// Checks that the form has the bytes it started with, after the changes of the <paramref name="method"/>.
        /// </summary>
        public void AssertUndone(MethodInfo method)
        {
            AssertBytes(first, encode(), method);
        }

        private void AssertBytes(byte[] expected, byte[] actual, MethodInfo method)
        {
            Assert.True(
                expected.AsSpan().SequenceEqual(actual),
                $"{form.GetType().Name}.{method.Name}: expected {Forms.Hex(expected)}, got {Forms.Hex(actual)}");
        }
    }

    /// <summary>
    /// A form of a type, with the checks of the functions that change it.
    /// </summary>
    private sealed record Form<T, TRef, TCodec>(
        Func<byte[], Changed<T, TRef, TCodec>> Create, Check<T, TRef, TCodec>[] Checks)
        where T : notnull
        where TCodec : IRefCodec<T, TRef>;

    /// <summary>
    /// The forms of a type whose functions change it.
    /// </summary>
    private static class Setters<T, TRef, TCodec>
        where T : notnull
        where TCodec : IRefCodec<T, TRef>
    {
        public static readonly Forms.CreateBuf CreateBuf = Forms.BufCreator(SchemaTypes.Form(typeof(T), "Buf"));

        public static readonly Form<T, TRef, TCodec>[] All = [.. Load()];

        /// <summary>
        /// Gets each form of the type.
        /// </summary>
        /// <remarks>
        /// Only a struct has a mutable ref and a mutable view.
        /// </remarks>
        private static IEnumerable<Form<T, TRef, TCodec>> Load()
        {
            Type type = typeof(T);
            yield return new Form<T, TRef, TCodec>(CreateBuffer, ChecksOf(SchemaTypes.Form(type, "Buf")));
            if (SchemaTypes.FindForm(type, "Mut") is { } mut)
            {
                yield return new Form<T, TRef, TCodec>(bytes => CreateMut(mut, bytes), ChecksOf(mut));
            }
            if (type.Assembly.GetType($"{type.Namespace}.I{type.Name}ViewMut") is { } view)
            {
                yield return new Form<T, TRef, TCodec>(CreateNative, ChecksOf(view));
            }
        }

        private static Check<T, TRef, TCodec>[] ChecksOf(Type form)
        {
            return [.. form.GetMethods().Select(FindCheck<T, TRef, TCodec>).OfType<Check<T, TRef, TCodec>>()];
        }

        private static Changed<T, TRef, TCodec> CreateBuffer(byte[] bytes)
        {
            object buf = CreateBuf(bytes);
            return new Changed<T, TRef, TCodec>(buf, () => (byte[])Forms.Call(buf, "Encode"), bytes);
        }

        private static Changed<T, TRef, TCodec> CreateMut(Type mut, byte[] bytes)
        {
            byte[] copy = [.. bytes];
            object form = mut.GetMethod("Create")!.Invoke(null, [new Memory<byte>(copy)])!;
            return new Changed<T, TRef, TCodec>(form, () => copy, bytes);
        }

        private static Changed<T, TRef, TCodec> CreateNative(byte[] bytes)
        {
            T value = Packet.Decode<T, TCodec>(bytes);
            return new Changed<T, TRef, TCodec>(value, () => Packet.Encode<T, TCodec>(value), bytes);
        }
    }
}
