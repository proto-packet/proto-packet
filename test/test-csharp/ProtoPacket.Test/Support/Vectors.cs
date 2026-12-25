using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.CompilerServices;
using System.Text.Json;
using Xunit;

namespace ProtoPacket.Test.Tests.Support;

/// <summary>
/// The test vectors every language shares: the values of the schema and the calls of services.
/// </summary>
internal static class Vectors
{
    /// <summary>
    /// Gets each vector of a value, as its type, its JSON and the hex of its bytes.
    /// </summary>
    public static TheoryData<string, string, string> All()
    {
        TheoryData<string, string, string> data = [];
        foreach (string line in File.ReadAllLines(Path("encodings.jsonl")))
        {
            using JsonDocument document = JsonDocument.Parse(line);
            JsonElement root = document.RootElement;
            data.Add(Text(root, "type"), Text(root, "json"), Text(root, "hex"));
        }
        return data;
    }

    /// <summary>
    /// Gets each vector of bytes that no reader takes, as its type, the hex of its bytes and its error.
    /// </summary>
    public static TheoryData<string, string, string> Invalid()
    {
        TheoryData<string, string, string> data = [];
        foreach (string line in File.ReadAllLines(Path("invalid.jsonl")))
        {
            using JsonDocument document = JsonDocument.Parse(line);
            JsonElement root = document.RootElement;
            data.Add(Text(root, "type"), Text(root, "hex"), Text(root, "error"));
        }
        return data;
    }

    /// <summary>
    /// Gets each vector of a JSON text, as its type, its JSON and the hex of the bytes it reads to.
    /// </summary>
    /// <remarks>
    /// A text that isn't read has no hex, and a value that has no JSON has no text.
    /// </remarks>
    public static TheoryData<string, string?, string?> Json()
    {
        TheoryData<string, string?, string?> data = [];
        foreach (string line in File.ReadAllLines(Path("json.jsonl")))
        {
            using JsonDocument document = JsonDocument.Parse(line);
            JsonElement root = document.RootElement;
            string? json = root.TryGetProperty("json", out JsonElement text) ? text.GetString() : null;
            string? hex = root.TryGetProperty("hex", out JsonElement bytes) ? bytes.GetString() : null;
            data.Add(Text(root, "type"), json, hex);
        }
        return data;
    }

    /// <summary>
    /// Gets the vectors of each type, as the type and the hex of the bytes of each of its values.
    /// </summary>
    public static TheoryData<string, string[]> ByType()
    {
        Dictionary<string, List<string>> types = [];
        foreach (string line in File.ReadAllLines(Path("encodings.jsonl")))
        {
            using JsonDocument document = JsonDocument.Parse(line);
            JsonElement root = document.RootElement;
            string type = Text(root, "type");
            if (!types.TryGetValue(type, out List<string>? hexes))
            {
                hexes = [];
                types.Add(type, hexes);
            }
            hexes.Add(Text(root, "hex"));
        }
        TheoryData<string, string[]> data = [];
        foreach (KeyValuePair<string, List<string>> type in types)
        {
            data.Add(type.Key, [.. type.Value]);
        }
        return data;
    }

    /// <summary>
    /// Gets each vector of a call, as its service, its call, its format and its request.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>A call has its response, or else the status of its error.</item>
    /// <item>A binary request or response is hex, and a JSON one is its text.</item>
    /// </list>
    /// </remarks>
    public static TheoryData<string, string, string, string, string?, int> Services()
    {
        TheoryData<string, string, string, string, string?, int> data = [];
        foreach (string line in File.ReadAllLines(Path("services.jsonl")))
        {
            using JsonDocument document = JsonDocument.Parse(line);
            JsonElement root = document.RootElement;
            string? response = null;
            int status = 200;
            if (root.TryGetProperty("status", out JsonElement error))
            {
                status = error.GetInt32();
            }
            else
            {
                response = Text(root, "response");
            }
            data.Add(
                Text(root, "service"),
                Text(root, "call"),
                Text(root, "format"),
                Text(root, "request"),
                response,
                status);
        }
        return data;
    }

    /// <summary>
    /// Gets the path of the file of vectors with the <paramref name="name"/>.
    /// </summary>
    /// <remarks>
    /// The file is found from the path of this source file.
    /// </remarks>
    private static string Path(string name, [CallerFilePath] string source = "")
    {
        string folder = System.IO.Path.GetDirectoryName(source)!;
        return System.IO.Path.Combine(folder, "..", "..", "..", "vectors", name);
    }

    /// <summary>
    /// Gets the text of the property with the <paramref name="name"/>.
    /// </summary>
    private static string Text(JsonElement element, string name)
    {
        return element.GetProperty(name).GetString() ?? throw new InvalidDataException(name);
    }
}
