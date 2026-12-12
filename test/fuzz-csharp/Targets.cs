using System;
using System.Linq;
using System.Text;

namespace ProtoPacket.Fuzz;

/// <summary>
/// The fuzz targets, by name.
/// </summary>
internal static class Targets
{
    /// <summary>
    /// The tokens of JSON text that the mutator inserts into the input of the <c>json</c> target.
    /// </summary>
    private static readonly string[] JsonTokens =
    [
        "{", "}", "[", "]", ":", ",", "\"", "\\", "\\u", "null", "true", "false", "0", "-1", "1e400",
        "0.5", "\"NaN\"", "\"Infinity\"", "18446744073709551616", "\\ud800", "\\udc00", "\"\"",
    ];

    /// <summary>
    /// Gets the names of the targets.
    /// </summary>
    public static string[] Names => ["decode", "json"];

    /// <summary>
    /// Finds the target with the <paramref name="name"/>.
    /// </summary>
    /// <exception cref="ArgumentException">There is no target with the name.</exception>
    public static Target Find(string name)
    {
        return name switch
        {
            "decode" => new Target(name, DecodeTarget.Checks(), []),
            "json" => new Target(name, JsonTarget.Checks(), [.. JsonTokens.Select(Encoding.UTF8.GetBytes)]),
            _ => throw new ArgumentException($"there is no target {name}, only {string.Join(", ", Names)}"),
        };
    }
}
