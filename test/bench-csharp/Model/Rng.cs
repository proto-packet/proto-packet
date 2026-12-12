namespace ProtoPacket.Bench.Model;

/// <summary>
/// A small generator of numbers, so the data is the same on every run, and the same as the Rust benchmark's.
/// </summary>
/// <param name="seed">The first state.</param>
internal sealed class Rng(ulong seed)
{
    private ulong _state = seed;

    /// <summary>
    /// Gets a number below the <paramref name="bound"/>.
    /// </summary>
    public ulong Below(ulong bound)
    {
        return Next() % bound;
    }

    /// <summary>
    /// Gets an item of the <paramref name="items"/>.
    /// </summary>
    public T Pick<T>(T[] items)
    {
        return items[(int)Below((ulong)items.Length)];
    }

    /// <summary>
    /// Gets a float from -100 to 100 with 3 decimals. It is never <c>-0.0</c> or a NaN.
    /// </summary>
    public float Float()
    {
        return (float)Below(200_000) / 1000f - 100f;
    }

    private ulong Next()
    {
        _state ^= _state << 13;
        _state ^= _state >> 7;
        _state ^= _state << 17;
        return unchecked(_state * 0x2545_F491_4F6C_DD1D);
    }
}
