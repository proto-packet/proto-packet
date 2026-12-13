using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Threading;

namespace ProtoPacket.Fuzz.Engine;

/// <summary>
/// Fuzzes a target for a time: it changes the inputs of its corpus, and keeps each one that reaches new code.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>The inputs of the corpus folder are run first, and each new input is saved there.</item>
/// <item>An input that fails, or that runs for more than 10 seconds, is saved in the artifacts folder.</item>
/// </list>
/// </remarks>
internal sealed class Campaign
{
    private const int MinMaxLength = 4096;
    private static readonly TimeSpan Timeout = TimeSpan.FromSeconds(10);
    private static readonly TimeSpan ReportEvery = TimeSpan.FromSeconds(10);

    private readonly Target _target;
    private readonly Coverage _coverage;
    private readonly string _corpusDir;
    private readonly string _artifactsDir;
    private readonly List<byte[]> _corpus = [];
    private readonly Stopwatch _clock = Stopwatch.StartNew();

    private byte[] _input = [];
    private long _inputStart = long.MaxValue;
    private long _runs;

    /// <summary>
    /// Creates a campaign of the <paramref name="target"/>, with the inputs of the <paramref name="corpusDir"/>.
    /// </summary>
    public Campaign(Target target, Coverage coverage, string corpusDir, string artifactsDir)
    {
        _target = target;
        _coverage = coverage;
        _corpusDir = corpusDir;
        _artifactsDir = artifactsDir;
        Directory.CreateDirectory(corpusDir);
        Directory.CreateDirectory(artifactsDir);
    }

    /// <summary>
    /// Fuzzes the target for the <paramref name="duration"/>.
    /// </summary>
    /// <returns>Whether every input passed.</returns>
    public bool Run(TimeSpan duration)
    {
        using Timer watchdog = new Timer(_ => CheckTimeout(), null, TimeSpan.FromSeconds(1), TimeSpan.FromSeconds(1));
        if (!RunCorpus())
        {
            return false;
        }
        int seed = Random.Shared.Next();
        Random random = new Random(seed);
        Console.WriteLine($"{_target.Name}: {_corpus.Count} inputs, {_coverage.Edges} edges, seed {seed}");
        Mutator mutator = new Mutator(random, _target.Dictionary);
        int maxLength = Math.Max(MinMaxLength, _corpus.Max(input => input.Length));
        TimeSpan end = _clock.Elapsed + duration;
        TimeSpan report = _clock.Elapsed + ReportEvery;
        while (_clock.Elapsed < end)
        {
            byte[] input = mutator.Mutate(_corpus[random.Next(_corpus.Count)], _corpus, maxLength);
            if (!RunInput(input, out bool isNew))
            {
                return false;
            }
            if (isNew)
            {
                Keep(input);
            }
            if (_clock.Elapsed >= report)
            {
                Report();
                report += ReportEvery;
            }
        }
        Report();
        return true;
    }

    /// <summary>
    /// Runs each input of the corpus folder, and keeps each one.
    /// </summary>
    private bool RunCorpus()
    {
        foreach (string file in Directory.GetFiles(_corpusDir))
        {
            byte[] input = File.ReadAllBytes(file);
            if (!RunInput(input, out _))
            {
                return false;
            }
            _corpus.Add(input);
        }
        if (_corpus.Count == 0)
        {
            _corpus.Add([]);
        }
        return true;
    }

    /// <summary>
    /// Runs the target over the <paramref name="input"/>, and finds if it reached new code.
    /// </summary>
    /// <returns>Whether the input passed. An input that fails is saved.</returns>
    private bool RunInput(byte[] input, out bool isNew)
    {
        _coverage.Clear();
        Volatile.Write(ref _input, input);
        Volatile.Write(ref _inputStart, _clock.ElapsedTicks);
        string? failure = _target.Run(input);
        Volatile.Write(ref _inputStart, long.MaxValue);
        _runs++;
        isNew = _coverage.Merge();
        if (failure is not null)
        {
            string path = Save(_artifactsDir, "crash-", input);
            Console.Error.WriteLine($"{_target.Name}: an input failed, saved in {path}");
            Console.Error.WriteLine($"input: {Convert.ToHexStringLower(input)}");
            Console.Error.WriteLine(failure);
            return false;
        }
        return true;
    }

    /// <summary>
    /// Keeps the <paramref name="input"/> in the corpus, and saves it in the corpus folder.
    /// </summary>
    private void Keep(byte[] input)
    {
        _corpus.Add(input);
        Save(_corpusDir, "", input);
    }

    /// <summary>
    /// Saves the input that is running, and exits, if it has run for too long.
    /// </summary>
    /// <remarks>
    /// The watchdog calls this on another thread, since the input never gives the thread back.
    /// </remarks>
    private void CheckTimeout()
    {
        long start = Volatile.Read(ref _inputStart);
        if (start == long.MaxValue || Stopwatch.GetElapsedTime(start, _clock.ElapsedTicks) < Timeout)
        {
            return;
        }
        byte[] input = Volatile.Read(ref _input);
        string path = Save(_artifactsDir, "timeout-", input);
        Console.Error.WriteLine($"{_target.Name}: an input ran for over {Timeout.TotalSeconds} seconds, saved in {path}");
        Console.Error.WriteLine($"input: {Convert.ToHexStringLower(input)}");
        Environment.Exit(1);
    }

    /// <summary>
    /// Prints the progress of the campaign.
    /// </summary>
    private void Report()
    {
        double seconds = _clock.Elapsed.TotalSeconds;
        Console.WriteLine(
            $"{_target.Name}: {seconds:F0} s, {_runs} runs, {_runs / seconds:F0} runs/s, {_corpus.Count} inputs, {_coverage.Edges} edges");
    }

    /// <summary>
    /// Saves the <paramref name="input"/> to the <paramref name="folder"/>, named by its hash.
    /// </summary>
    private static string Save(string folder, string prefix, byte[] input)
    {
        string path = Path.Combine(folder, prefix + Convert.ToHexStringLower(SHA256.HashData(input))[..40]);
        File.WriteAllBytes(path, input);
        return path;
    }
}
