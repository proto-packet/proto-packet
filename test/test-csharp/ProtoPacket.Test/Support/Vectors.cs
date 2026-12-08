using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.CompilerServices;
using System.Text.Json;
using Xunit;

namespace ProtoPacket.Test.Tests.Support;

/// <summary>
/// The test vectors every language shares: the JSON and the bytes of values of the schema.
/// </summary>
internal static class Vectors
{
    /// <summary>
    /// Gets each vector, as its type, its JSON and the hex of its bytes.
    /// </summary>
    public static TheoryData<string, string, string> All()
    {
        TheoryData<string, string, string> data = [];
        foreach (string line in File.ReadAllLines(Path()))
        {
            using JsonDocument document = JsonDocument.Parse(line);
            JsonElement root = document.RootElement;
            data.Add(Text(root, "type"), Text(root, "json"), Text(root, "hex"));
        }
        return data;
    }

    /// <summary>
    /// Gets the path of the file of the vectors, from the path of this source file.
    /// </summary>
    private static string Path([CallerFilePath] string source = "")
    {
        string folder = System.IO.Path.GetDirectoryName(source)!;
        return System.IO.Path.Combine(folder, "..", "..", "..", "vectors", "encodings.jsonl");
    }

    /// <summary>
    /// Gets the text of the property with the <paramref name="name"/>.
    /// </summary>
    private static string Text(JsonElement element, string name)
    {
        return element.GetProperty(name).GetString() ?? throw new InvalidDataException(name);
    }
}
