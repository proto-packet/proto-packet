using System;
using BenchmarkDotNet.Configs;
using BenchmarkDotNet.Reports;
using BenchmarkDotNet.Running;
using ProtoPacket.Bench.Cases;

namespace ProtoPacket.Bench;

/// <summary>
/// Measures the speed and the size of the generated ProtoPacket C# code. See the <c>README.md</c>.
/// </summary>
public static class Program
{
    /// <summary>
    /// Runs the benchmarks with the arguments of BenchmarkDotNet, or checks every case with <c>--check</c>.
    /// </summary>
    public static void Main(string[] args)
    {
        if (args is ["--check"])
        {
            Check();
            return;
        }
        BenchmarkRunner.Run<Benchmarks>(Config(), args);
    }

    /// <summary>
    /// Gets the config of the benchmarks, which shows the whole name of each case.
    /// </summary>
    private static ManualConfig Config()
    {
        return DefaultConfig.Instance.WithSummaryStyle(SummaryStyle.Default.WithMaxParameterColumnWidth(40));
    }

    /// <summary>
    /// Checks every case, and prints the size of each.
    /// </summary>
    private static void Check()
    {
        Console.WriteLine("| case | bytes | JSON bytes |");
        Console.WriteLine("|---|---:|---:|");
        foreach (string name in CaseList.Names)
        {
            ICase checkedCase = CaseList.Create(name);
            Console.WriteLine($"| {name} | {checkedCase.Size:N0} | {checkedCase.JsonSize:N0} |");
        }
    }
}
