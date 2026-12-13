using System.Buffers;
using System.Collections.Generic;
using BenchmarkDotNet.Attributes;
using BenchmarkDotNet.Order;
using ProtoPacket.Bench.Cases;

namespace ProtoPacket.Bench;

/// <summary>
/// Times each measurement of each case. Each time is for one whole value of the dataset. (ex: the whole log)
/// </summary>
/// <remarks>
/// A case is checked before it is timed, so a measurement that reads a wrong value can't post a fast number.
/// </remarks>
[MemoryDiagnoser]
[Orderer(SummaryOrderPolicy.Declared)]
public class Benchmarks
{
    private readonly ArrayBufferWriter<byte> _buffer = new ArrayBufferWriter<byte>();
    private ICase _case = null!;

    /// <summary>
    /// Gets the name of each case.
    /// </summary>
    public static IEnumerable<string> Cases => CaseList.Names;

    /// <summary>
    /// Gets or sets the name of the case that is timed.
    /// </summary>
    [ParamsSource(nameof(Cases))]
    public string Case { get; set; } = "";

    /// <summary>
    /// Creates the case and checks it.
    /// </summary>
    [GlobalSetup]
    public void Setup()
    {
        _case = CaseList.Create(Case);
    }

    /// <summary>
    /// Encodes the native value, which is already built, to a buffer that is reused.
    /// </summary>
    [Benchmark(Description = "encode")]
    public void Encode()
    {
        _case.Encode(_buffer);
    }

    /// <summary>
    /// Decodes the bytes, which aren't trusted, to a native value.
    /// </summary>
    [Benchmark(Description = "decode")]
    public object Decode()
    {
        return _case.Decode();
    }

    /// <summary>
    /// Validates the bytes, without reading the values.
    /// </summary>
    [Benchmark(Description = "validate")]
    public void Validate()
    {
        _case.Validate();
    }

    /// <summary>
    /// Validates the bytes, and then reads every field of a ref into a checksum.
    /// </summary>
    [Benchmark(Description = "read all")]
    public ulong ReadAll()
    {
        return _case.ReadAll();
    }

    /// <summary>
    /// Reads every field of a ref into a checksum, with no validation.
    /// </summary>
    [Benchmark(Description = "read all trusted")]
    public ulong ReadAllTrusted()
    {
        return _case.ReadAllTrusted();
    }

    /// <summary>
    /// Reads one field of a late element of a ref, with no validation.
    /// </summary>
    [Benchmark(Description = "read one")]
    public ulong ReadOne()
    {
        return _case.ReadOne();
    }

    /// <summary>
    /// Builds the native value from the data of the program, and encodes it.
    /// </summary>
    [Benchmark(Description = "build native")]
    public void BuildNative()
    {
        _case.BuildNative(_buffer);
    }

    /// <summary>
    /// Encodes the data of the program with the generated builder, with no native value.
    /// </summary>
    [Benchmark(Description = "build")]
    public void Build()
    {
        _case.Build(_buffer);
    }

    /// <summary>
    /// Writes the JSON text of the native value.
    /// </summary>
    [Benchmark(Description = "to json")]
    public string ToJson()
    {
        return _case.ToJson();
    }

    /// <summary>
    /// Reads a native value from the UTF-8 JSON text.
    /// </summary>
    [Benchmark(Description = "from json")]
    public object FromJson()
    {
        return _case.FromJson();
    }
}
