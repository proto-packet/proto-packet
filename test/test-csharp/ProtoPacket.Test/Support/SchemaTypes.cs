using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Reflection;
using System.Runtime.ExceptionServices;
using System.Text;
using ProtoPacket.Test.Structs.Nested;

namespace ProtoPacket.Test.Tests.Support;

/// <summary>
/// The generated types of the schema of the tests, by their names in the schema.
/// </summary>
internal static class SchemaTypes
{
    private const string Package = "ProtoPacket.Test.";

    /// <summary>
    /// The names in the schema of the types that C# renames, by their names in C#.
    /// </summary>
    private static readonly Dictionary<string, string> Renamed = new()
    {
        ["renames.NodeLink"] = "renames.NodeRef",
    };

    private static readonly Dictionary<string, (Type Type, Type Codec)> Types = Load();

    /// <summary>
    /// Gets each generated type with a codec, and its codec, by its name in the schema.
    /// </summary>
    public static IReadOnlyDictionary<string, (Type Type, Type Codec)> All => Types;

    /// <summary>
    /// Calls a generic method of the <paramref name="owner"/> with a type and its codec.
    /// </summary>
    /// <remarks>
    /// The <paramref name="type"/> is the name of the type in the schema.
    /// </remarks>
    public static void Call(Type owner, string name, string type, params object?[] args)
    {
        (Type value, Type codec) = Types[type];
        Invoke(owner, name, [value, codec], args);
    }

    /// <summary>
    /// Calls a generic method of the <paramref name="owner"/> with a type, its ref and its codec.
    /// </summary>
    /// <remarks>
    /// The <paramref name="type"/> is the name of the type in the schema.
    /// </remarks>
    public static void CallWithRef(Type owner, string name, string type, params object?[] args)
    {
        (Type value, Type codec) = Types[type];
        Type reference = Form(value, "Ref");
        Invoke(owner, name, [value, reference, codec], args);
    }

    /// <summary>
    /// Gets the type of the form of the <paramref name="type"/> with the <paramref name="suffix"/>, or <c>null</c> if it has none.
    /// </summary>
    public static Type? FindForm(Type type, string suffix)
    {
        return type.Assembly.GetType($"{type.FullName}{suffix}");
    }

    /// <summary>
    /// Gets the type of the form of the <paramref name="type"/> with the <paramref name="suffix"/>.
    /// </summary>
    public static Type Form(Type type, string suffix)
    {
        return FindForm(type, suffix) ?? throw new InvalidOperationException($"{type} has no {suffix}");
    }

    /// <summary>
    /// Gets the type of the view of the <paramref name="type"/>.
    /// </summary>
    public static Type View(Type type)
    {
        string name = $"{type.Namespace}.I{type.Name}View";
        return type.Assembly.GetType(name) ?? throw new InvalidOperationException(name);
    }

    /// <summary>
    /// Calls the generic method with the <paramref name="name"/> of the <paramref name="owner"/> with the <paramref name="types"/>.
    /// </summary>
    private static void Invoke(Type owner, string name, Type[] types, object?[] args)
    {
        BindingFlags flags = BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Static;
        MethodInfo method = owner.GetMethod(name, flags)!;
        try
        {
            method.MakeGenericMethod(types).Invoke(null, args);
        }
        catch (TargetInvocationException exception) when (exception.InnerException is not null)
        {
            ExceptionDispatchInfo.Capture(exception.InnerException).Throw();
        }
    }

    /// <summary>
    /// Finds each generated type with a codec, by its name in the schema. (ex: <c>a.b.Point</c>)
    /// </summary>
    private static Dictionary<string, (Type, Type)> Load()
    {
        Assembly assembly = typeof(Point).Assembly;
        Dictionary<string, (Type, Type)> types = [];
        foreach (Type type in assembly.GetTypes().Where(type => !type.IsNested))
        {
            string? ns = type.Namespace;
            Type? codec = assembly.GetType($"{type.FullName}Codec");
            if (ns is null || !ns.StartsWith(Package, StringComparison.Ordinal) || codec is null)
            {
                continue;
            }
            IEnumerable<string> mods = ns[Package.Length..].Split('.').Select(SnakeCase);
            string name = $"{string.Join('.', mods)}.{type.Name}";
            types[Renamed.GetValueOrDefault(name, name)] = (type, codec);
        }
        return types;
    }

    /// <summary>
    /// Converts the segment of a namespace to the name of its module. (ex: <c>OptionalValues_</c>)
    /// </summary>
    private static string SnakeCase(string segment)
    {
        StringBuilder name = new StringBuilder();
        foreach (char c in segment.TrimEnd('_'))
        {
            if (char.IsUpper(c) && name.Length > 0)
            {
                name.Append('_');
            }
            name.Append(char.ToLower(c, CultureInfo.InvariantCulture));
        }
        return name.ToString();
    }
}
