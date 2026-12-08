namespace ProtoPacket.Codecs;

/// <summary>
/// The constants of the codecs.
/// </summary>
public static class Codec
{
    /// <summary>
    /// The size of a variable-size value.
    /// </summary>
    public const int VariableSize = -1;

    /// <summary>
    /// The size of an end, and of the count of a list that stores its count.
    /// </summary>
    public const int EndSize = 4;

    /// <summary>
    /// The most levels a value nests, counting itself.
    /// </summary>
    public const int MaxLevels = 64;

    /// <summary>
    /// Gets the levels that are left below a struct, a message or a variant.
    /// </summary>
    /// <exception cref="PacketException">No level is left for the value.</exception>
    public static int Below(int levels)
    {
        if (levels <= 0)
        {
            throw new PacketException(PacketError.NestedTooDeep);
        }
        return levels - 1;
    }
}
