using System.Collections.Generic;

namespace ProtoPacket.Codecs;

/// <summary>
/// The comparer of values in the order of their codec.
/// </summary>
public readonly struct CodecComparer<T, TCodec> : IComparer<T>, IEqualityComparer<T>
    where TCodec : ICodec<T>
{
    /// <summary>
    /// Gets the comparer as an object, for a sorted collection.
    /// </summary>
    public static IComparer<T> Instance { get; } = new CodecComparer<T, TCodec>();

    /// <inheritdoc/>
    public int Compare(T? x, T? y)
    {
        return TCodec.Compare(x!, y!);
    }

    /// <inheritdoc/>
    public bool Equals(T? x, T? y)
    {
        return TCodec.AreEqual(x!, y!);
    }

    /// <inheritdoc/>
    public int GetHashCode(T obj)
    {
        return TCodec.Hash(obj);
    }
}
