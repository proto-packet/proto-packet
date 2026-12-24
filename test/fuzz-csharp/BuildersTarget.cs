using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using ProtoPacket.Codecs;
using ProtoPacket.Test.Tests.Support;

namespace ProtoPacket.Fuzz;

/// <summary>
/// The <c>builders</c> target: any bytes as an encoding of each struct, message and variant, whose value is built.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>The builder of a native value must encode to the bytes.</item>
/// <item>A builder of the values of the program must too, with the entries of its maps and sets in reverse.</item>
/// </list>
/// </remarks>
internal static class BuildersTarget
{
    /// <summary>
    /// Gets the check of each type.
    /// </summary>
    public static Dictionary<string, Action<byte[]>> Checks()
    {
        BindingFlags flags = BindingFlags.NonPublic | BindingFlags.Static;
        return Target.Checks(typeof(BuildersTarget).GetMethod(nameof(Check), flags)!);
    }

    private static void Check<T, TRef, TCodec>(byte[] bytes)
        where T : notnull
        where TCodec : IRefCodec<T, TRef>
    {
        T value;
        try
        {
            value = Packet.Decode<T, TCodec>(bytes);
        }
        catch (PacketException)
        {
            return;
        }
        Type builder = SchemaTypes.Form(typeof(T), "Builder");
        Forms.AssertEncodes(builder.GetMethod("From")!.Invoke(null, [value])!, bytes);
        Forms.AssertEncodes(Build(builder, value)!, bytes);
    }

    /// <summary>
    /// Builds the value of the <paramref name="target"/> type from the <paramref name="native"/> value.
    /// </summary>
    /// <remarks>
    /// The type is one that a property of a builder has, or a native type.
    /// </remarks>
    private static object? Build(Type target, object? native)
    {
        Type type = Nullable.GetUnderlyingType(target) ?? target;
        if (native is null || type.IsInstanceOfType(native))
        {
            return native;
        }
        if (native is byte[] bytes)
        {
            return new ReadOnlyMemory<byte>(bytes);
        }
        if (type.IsGenericType)
        {
            return BuildGeneric(type, type.GetGenericTypeDefinition(), type.GetGenericArguments(), native);
        }
        return type.IsAbstract ? BuildCase(type, native) : BuildFields(type, native);
    }

    /// <summary>
    /// Builds a boxed builder, an option or a collection, which is of the <paramref name="args"/>.
    /// </summary>
    private static object BuildGeneric(Type type, Type definition, Type[] args, object native)
    {
        if (definition == typeof(Boxed<>))
        {
            return Activator.CreateInstance(type, [Build(args[0], native)])!;
        }
        if (definition == typeof(Option<>))
        {
            return (bool)Get(native, "HasValue")!
                ? Activator.CreateInstance(type, [Build(args[0], Get(native, "Value"))])!
                : Activator.CreateInstance(type)!;
        }
        bool isMap = definition == typeof(BuildMap<,,,>);
        Type element = isMap ? typeof(KeyValuePair<,>).MakeGenericType(args[0], args[2]) : args[0];
        List<object?> values = [];
        foreach (object? value in (IEnumerable)native)
        {
            values.Add(isMap
                ? Activator.CreateInstance(element, [Get(value!, "Key"), Build(args[2], Get(value!, "Value"))])
                : Build(element, value));
        }
        if (isMap || definition == typeof(BuildSet<,>))
        {
            values.Reverse();
        }
        Array elements = Array.CreateInstance(element, values.Count);
        ((ICollection)values).CopyTo(elements, 0);
        return type.GetMethod("Of", [elements.GetType()])!.Invoke(null, [elements])!;
    }

    /// <summary>
    /// Builds the case of a variant, whose native value has a property of each parameter.
    /// </summary>
    private static object BuildCase(Type type, object native)
    {
        ConstructorInfo create = type.GetNestedType(native.GetType().Name)!.GetConstructors().Single();
        IEnumerable<object?> args = create.GetParameters().Select(
            parameter => Build(parameter.ParameterType, Get(native, PascalCase(parameter.Name!))));
        return create.Invoke([.. args]);
    }

    /// <summary>
    /// Builds a struct or a message, whose builder has the properties of its native value.
    /// </summary>
    private static object BuildFields(Type type, object native)
    {
        object builder = Activator.CreateInstance(type)!;
        foreach (PropertyInfo property in type.GetProperties())
        {
            property.SetValue(builder, Build(property.PropertyType, Get(native, property.Name)));
        }
        return builder;
    }

    /// <summary>
    /// Gets the value of the property with the <paramref name="name"/> of the <paramref name="native"/> value.
    /// </summary>
    private static object? Get(object native, string name)
    {
        PropertyInfo property = native.GetType().GetProperty(name)
            ?? throw new InvalidOperationException($"{native.GetType()} has no {name}");
        return property.GetValue(native);
    }

    private static string PascalCase(string name)
    {
        return char.ToUpperInvariant(name[0]) + name[1..];
    }
}
