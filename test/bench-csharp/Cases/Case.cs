using System;
using System.Buffers;
using System.Text;
using ProtoPacket.Bench.Model;
using ProtoPacket.Codecs;

namespace ProtoPacket.Bench.Cases;

/// <summary>
/// A dataset in a flavour of the schema, whose root type is <typeparamref name="T"/>.
/// </summary>
/// <remarks>
/// A case of a dataset gives how to build each form from the data, and how to read a ref into a checksum.
/// </remarks>
internal abstract class Case<TData, T, TRef, TCodec> : ICase
    where TData : IDataset
    where TCodec : IRefCodec<T, TRef>
{
    private readonly T _native;
    private readonly byte[] _bytes;
    private readonly byte[] _json;

    /// <summary>
    /// Creates the case of the <paramref name="data"/>, in the <paramref name="flavour"/>.
    /// </summary>
    /// <remarks>
    /// The <paramref name="native"/> value is built from the data before the timing.
    /// </remarks>
    protected Case(TData data, string flavour, T native)
    {
        Data = data;
        Name = $"{data.Title} ({flavour})";
        _native = native;
        _bytes = Packet.Encode<T, TCodec>(native);
        _json = Encoding.UTF8.GetBytes(Packet.ToJson<T, TCodec>(native));
    }

    /// <summary>
    /// Gets the data of the dataset.
    /// </summary>
    protected TData Data { get; }

    /// <inheritdoc/>
    public string Name { get; }

    /// <inheritdoc/>
    public int Size => _bytes.Length;

    /// <inheritdoc/>
    public int JsonSize => _json.Length;

    /// <inheritdoc/>
    public void Encode(ArrayBufferWriter<byte> buffer)
    {
        buffer.ResetWrittenCount();
        Packet.Encode<T, TCodec>(_native, buffer);
    }

    /// <inheritdoc/>
    public object Decode()
    {
        return Packet.Decode<T, TCodec>(_bytes)!;
    }

    /// <inheritdoc/>
    public void Validate()
    {
        Packet.Validate<T, TRef, TCodec>(_bytes);
    }

    /// <inheritdoc/>
    public ulong ReadAll()
    {
        return Sum(Packet.Ref<T, TRef, TCodec>(_bytes));
    }

    /// <inheritdoc/>
    public ulong ReadAllTrusted()
    {
        return Sum(TCodec.ReadRef(_bytes));
    }

    /// <inheritdoc/>
    public ulong ReadOne()
    {
        return One(TCodec.ReadRef(_bytes));
    }

    /// <inheritdoc/>
    public void BuildNative(ArrayBufferWriter<byte> buffer)
    {
        buffer.ResetWrittenCount();
        Packet.Encode<T, TCodec>(ToNative(Data), buffer);
    }

    /// <inheritdoc/>
    public void Build(ArrayBufferWriter<byte> buffer)
    {
        buffer.ResetWrittenCount();
        WriteBuilder(Data, buffer);
    }

    /// <inheritdoc/>
    public string ToJson()
    {
        return Packet.ToJson<T, TCodec>(_native);
    }

    /// <inheritdoc/>
    public object FromJson()
    {
        return Packet.FromJson<T, TCodec>(_json)!;
    }

    /// <inheritdoc/>
    public void Check()
    {
        ArrayBufferWriter<byte> buffer = new ArrayBufferWriter<byte>();
        Encode(buffer);
        Expect("encode", buffer.WrittenSpan.SequenceEqual(_bytes));
        Expect("decode", TCodec.AreEqual((T)Decode(), _native));
        Validate();
        Expect("read all", ReadAll() == Data.Checksum());
        Expect("read all trusted", ReadAllTrusted() == Data.Checksum());
        Expect("read one", ReadOne() == Data.ReadOne());
        BuildNative(buffer);
        Expect("build native", buffer.WrittenSpan.SequenceEqual(_bytes));
        Build(buffer);
        Expect("build", buffer.WrittenSpan.SequenceEqual(_bytes));
        Expect("to json", Encoding.UTF8.GetBytes(ToJson()).AsSpan().SequenceEqual(_json));
        Expect("from json", TCodec.AreEqual((T)FromJson(), _native));
    }

    /// <summary>
    /// Builds the native value of the <paramref name="data"/>.
    /// </summary>
    protected abstract T ToNative(TData data);

    /// <summary>
    /// Encodes the <paramref name="data"/> to the <paramref name="buffer"/> with the generated builder.
    /// </summary>
    protected abstract void WriteBuilder(TData data, IBufferWriter<byte> buffer);

    /// <summary>
    /// Reads every field of the <paramref name="reference"/> into a checksum, in the order of <see cref="IDataset.Checksum"/>.
    /// </summary>
    protected abstract ulong Sum(TRef reference);

    /// <summary>
    /// Reads the value of <see cref="IDataset.ReadOne"/> from the <paramref name="reference"/>.
    /// </summary>
    protected abstract ulong One(TRef reference);

    private void Expect(string measurement, bool isRight)
    {
        if (!isRight)
        {
            throw new InvalidOperationException($"{Name}: {measurement} gives a wrong value");
        }
    }
}
