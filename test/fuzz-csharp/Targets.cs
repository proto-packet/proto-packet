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
    /// The tokens of JSON text that the mutator inserts into the input of a target that reads JSON.
    /// </summary>
    private static readonly string[] JsonTokens =
    [
        "{", "}", "[", "]", ":", ",", "\"", "\\", "\\u", "null", "true", "false", "0", "-1", "1e400",
        "0.5", "\"NaN\"", "\"Infinity\"", "18446744073709551616", "\\ud800", "\\udc00", "\"\"",
    ];

    /// <summary>
    /// The tokens of a query and a content type that the mutator inserts into the input of the <c>router</c> target.
    /// </summary>
    private static readonly string[] RouterTokens =
    [
        "\n", "&", "=", "fmt=", "fmt=json", "fmt=binary", "?", ";", " ", "application/json",
        "application/octet-stream", "charset=utf-8", "POST", "Bearer ok",
    ];

    /// <summary>
    /// Gets the names of the targets.
    /// </summary>
    public static string[] Names => ["builders", "decode", "json", "router", "services", "setters"];

    /// <summary>
    /// Finds the target with the <paramref name="name"/>.
    /// </summary>
    /// <exception cref="ArgumentException">There is no target with the name.</exception>
    public static Target Find(string name)
    {
        return name switch
        {
            "builders" => new Target(name, BuildersTarget.Checks(), []),
            "decode" => new Target(name, DecodeTarget.Checks(), []),
            "json" => new Target(name, JsonTarget.Checks(), Dictionary(JsonTokens)),
            "router" => new Target(name, RouterTarget.Checks(), Dictionary([.. RouterTokens, .. JsonTokens])),
            "services" => new Target(name, ServicesTarget.Checks(), Dictionary(JsonTokens)),
            "setters" => new Target(name, SettersTarget.Checks(), []),
            _ => throw new ArgumentException($"there is no target {name}, only {string.Join(", ", Names)}"),
        };
    }

    /// <summary>
    /// Gets the bytes of each of the <paramref name="tokens"/>.
    /// </summary>
    private static byte[][] Dictionary(string[] tokens)
    {
        return [.. tokens.Select(Encoding.UTF8.GetBytes)];
    }
}
