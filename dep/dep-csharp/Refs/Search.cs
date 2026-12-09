using ProtoPacket.Codecs;

namespace ProtoPacket;

/// <summary>
/// The search of the strictly increasing keys of a set or a map.
/// </summary>
internal static class Search
{
    /// <summary>
    /// Gets the index of the <paramref name="key"/> in the <paramref name="keys"/>, or -1.
    /// </summary>
    public static int Find<T, TRef, TCodec>(ListRef<T, TRef, TCodec> keys, T key)
        where TCodec : IRefCodec<T, TRef>
    {
        int low = 0;
        int high = keys.Count - 1;
        while (low <= high)
        {
            int middle = low + ((high - low) >> 1);
            int order = TCodec.Compare(keys.Decode(middle), key);
            if (order == 0)
            {
                return middle;
            }
            if (order < 0)
            {
                low = middle + 1;
            }
            else
            {
                high = middle - 1;
            }
        }
        return -1;
    }
}
