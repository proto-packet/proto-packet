using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using ProtoPacket.Fuzz.Engine;

namespace ProtoPacket.Fuzz;

/// <summary>
/// Fuzzes the generated ProtoPacket C# code. See the <c>README.md</c> for the commands.
/// </summary>
internal static class Program
{
    private const string Usage = """
        usage:
          ProtoPacket.Fuzz run <target> <file or folder>...
          ProtoPacket.Fuzz fuzz <target> <seconds> <corpus folder> <artifacts folder>
          ProtoPacket.Fuzz instrument <assembly>...
        """;

    private static int Main(string[] args)
    {
        try
        {
            return args switch
            {
                ["run", string target, .. string[] paths] when paths.Length > 0 => Run(target, paths),
                ["fuzz", string target, string seconds, string corpus, string artifacts] =>
                    Fuzz(target, Seconds(seconds), corpus, artifacts),
                ["instrument", .. string[] assemblies] when assemblies.Length > 0 => Instrument(assemblies),
                _ => Fail(Usage),
            };
        }
        catch (ArgumentException exception)
        {
            return Fail($"{exception.Message}\n{Usage}");
        }
    }

    /// <summary>
    /// Runs the <paramref name="target"/> once over each file, and each file of each folder, of the <paramref name="paths"/>.
    /// </summary>
    private static int Run(string target, string[] paths)
    {
        using Coverage coverage = new Coverage();
        Target check = Targets.Find(target);
        List<string> files = [.. paths.SelectMany(Files)];
        foreach (string file in files)
        {
            byte[] input = File.ReadAllBytes(file);
            if (!check.HasType(input))
            {
                Console.Error.WriteLine($"{file}: the input doesn't start with the line of a type or a call");
                return 1;
            }
            if (check.Run(input) is { } failure)
            {
                Console.Error.WriteLine($"{file}: {failure}");
                return 1;
            }
        }
        Console.WriteLine($"{target}: {files.Count} inputs passed");
        return 0;
    }

    /// <summary>
    /// Fuzzes the <paramref name="target"/> for the <paramref name="seconds"/>, from the inputs of the <paramref name="corpus"/>.
    /// </summary>
    private static int Fuzz(string target, int seconds, string corpus, string artifacts)
    {
        // the coverage is first, since a target of services creates them with instrumented code
        using Coverage coverage = new Coverage();
        Target check = Targets.Find(target);
        Campaign campaign = new Campaign(check, coverage, corpus, artifacts);
        return campaign.Run(TimeSpan.FromSeconds(seconds)) ? 0 : 1;
    }

    /// <summary>
    /// Instruments each of the <paramref name="assemblies"/> in place, so its branches are counted.
    /// </summary>
    /// <remarks>
    /// An assembly must be instrumented before it is loaded, so this command loads none of them.
    /// </remarks>
    private static int Instrument(string[] assemblies)
    {
        foreach (string assembly in assemblies)
        {
            int types = SharpFuzz.Fuzzer.Instrument(assembly, static _ => true, SharpFuzz.Options.Value).Count();
            Console.WriteLine($"{assembly}: {types} types instrumented");
        }
        return 0;
    }

    /// <summary>
    /// Gets the files of the <paramref name="path"/>, which is a file or a folder, in order.
    /// </summary>
    private static IEnumerable<string> Files(string path)
    {
        if (!Directory.Exists(path))
        {
            return [path];
        }
        return Directory.GetFiles(path).Order(StringComparer.Ordinal);
    }

    /// <summary>
    /// Parses the number of seconds of a run, which is at least 1.
    /// </summary>
    private static int Seconds(string text)
    {
        if (!int.TryParse(text, NumberStyles.None, CultureInfo.InvariantCulture, out int seconds) || seconds < 1)
        {
            throw new ArgumentException($"the seconds must be a whole number above 0: {text}");
        }
        return seconds;
    }

    private static int Fail(string message)
    {
        Console.Error.WriteLine(message);
        return 2;
    }
}
