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

    private static readonly Dictionary<string, (Type Type, Type Codec)> Types = Load();

    /// <summary>
    /// Calls a generic method of the <paramref name="owner"/> with a type and its codec.
    /// </summary>
    /// <remarks>
    /// The <paramref name="type"/> is the name of the type in the schema.
    /// </remarks>
    public static void Call(Type owner, string name, string type, params object[] args)
    {
        (Type value, Type codec) = Types[type];
        BindingFlags flags = BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Static;
        MethodInfo method = owner.GetMethod(name, flags)!;
        try
        {
            method.MakeGenericMethod(value, codec).Invoke(null, args);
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
            types[$"{string.Join('.', mods)}.{type.Name}"] = (type, codec);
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
