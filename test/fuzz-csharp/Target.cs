using System;
using System.Collections.Generic;
using System.Reflection;
using System.Text;
using ProtoPacket.Test.Tests.Support;

namespace ProtoPacket.Fuzz;

/// <summary>
/// A fuzz target: a check of any input as a value of a generated type, or as a request of a service.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>An input is the name of the type in the schema, then a line feed, then the value.</item>
/// <item>A target of services has the path of a call in place of the type. (ex: <c>services.Greeter/greet</c>)</item>
/// <item>An input without a line feed, or with the name of no check, passes.</item>
/// </list>
/// </remarks>
/// <param name="name">The name of the target.</param>
/// <param name="checks">The check of each type or call, by its name.</param>
/// <param name="dictionary">The tokens the mutator inserts, besides random bytes.</param>
internal sealed class Target(string name, Dictionary<string, Action<byte[]>> checks, byte[][] dictionary)
{
    /// <summary>
    /// Gets the name of the target.
    /// </summary>
    public string Name { get; } = name;

    /// <summary>
    /// Gets the tokens the mutator inserts, besides random bytes.
    /// </summary>
    public byte[][] Dictionary { get; } = dictionary;

    /// <summary>
    /// Runs the check of the type of the <paramref name="input"/> over its value.
    /// </summary>
    /// <returns>The failure of the check, or <c>null</c> if it passes.</returns>
    public string? Run(byte[] input)
    {
        if (Find(input) is not (string type, Action<byte[]> check))
        {
            return null;
        }
        try
        {
            check(input[(Array.IndexOf(input, (byte)'\n') + 1)..]);
            return null;
        }
        catch (Exception exception)
        {
            return $"{type}: {exception}";
        }
    }

    /// <summary>
    /// Checks if the <paramref name="input"/> starts with the line of a type.
    /// </summary>
    public bool HasType(byte[] input)
    {
        return Find(input) is not null;
    }

    /// <summary>
    /// Finds the type of the <paramref name="input"/> and its check, or <c>null</c> if it has none.
    /// </summary>
    private (string, Action<byte[]>)? Find(byte[] input)
    {
        int end = Array.IndexOf(input, (byte)'\n');
        if (end < 0)
        {
            return null;
        }
        string type = Encoding.UTF8.GetString(input, 0, end);
        return checks.TryGetValue(type, out Action<byte[]>? check) ? (type, check) : null;
    }

    /// <summary>
    /// Creates the check of each generated struct, message and variant with the generic <paramref name="method"/>.
    /// </summary>
    /// <remarks>
    /// The method has the type parameters <c>T</c>, <c>TRef</c> and <c>TCodec</c>, and takes the value.
    /// </remarks>
    public static Dictionary<string, Action<byte[]>> Checks(MethodInfo method)
    {
        Dictionary<string, Action<byte[]>> checks = [];
        foreach ((string name, (Type type, Type codec)) in SchemaTypes.All)
        {
            if (SchemaTypes.FindForm(type, "Ref") is { } reference)
            {
                checks[name] = method.MakeGenericMethod(type, reference, codec).CreateDelegate<Action<byte[]>>();
            }
        }
        return checks;
    }
}
