using System;
using System.Runtime.InteropServices;
using SharpFuzz.Common;

namespace ProtoPacket.Fuzz.Engine;

/// <summary>
/// The branches that the instrumented code takes, in the map that SharpFuzz counts them in.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>Each branch adds 1 to a byte of the map, which is the edge from the branch before it.</item>
/// <item>A count is kept by its bucket, like AFL's: 1, 2, 3, 4 to 7, 8 to 15, 16 to 31, 32 to 127 and 128 up.</item>
/// <item>Code that isn't instrumented doesn't use the map.</item>
/// </list>
/// </remarks>
internal sealed unsafe class Coverage : IDisposable
{
    private const int Size = 1 << 16;

    private readonly byte* _map;
    private readonly byte[] _seen = new byte[Size];

    /// <summary>
    /// Creates the map, which the instrumented code counts in from now on.
    /// </summary>
    public Coverage()
    {
        _map = (byte*)NativeMemory.AllocZeroed(Size);
        Trace.SharedMem = _map;
        Trace.PrevLocation = 0;
    }

    /// <summary>
    /// Gets the number of edges that any run has taken.
    /// </summary>
    public int Edges { get; private set; }

    /// <summary>
    /// Clears the counts, before a run.
    /// </summary>
    public void Clear()
    {
        NativeMemory.Clear(_map, Size);
        Trace.PrevLocation = 0;
    }

    /// <summary>
    /// Adds the counts of the last run, and checks if it took an edge, or an edge a number of times, that no run took before.
    /// </summary>
    public bool Merge()
    {
        bool isNew = false;
        ulong* words = (ulong*)_map;
        for (int word = 0; word < Size / sizeof(ulong); word++)
        {
            if (words[word] == 0)
            {
                continue;
            }
            for (int index = word * sizeof(ulong); index < (word + 1) * sizeof(ulong); index++)
            {
                byte bucket = Bucket(_map[index]);
                if ((_seen[index] & bucket) != bucket)
                {
                    Edges += _seen[index] == 0 ? 1 : 0;
                    _seen[index] |= bucket;
                    isNew = true;
                }
            }
        }
        return isNew;
    }

    /// <inheritdoc/>
    public void Dispose()
    {
        Trace.SharedMem = null;
        NativeMemory.Free(_map);
    }

    /// <summary>
    /// Gets the bit of the bucket of the <paramref name="count"/>, or 0 if it is 0.
    /// </summary>
    private static byte Bucket(byte count)
    {
        return count switch
        {
            0 => 0,
            <= 3 => (byte)(1 << (count - 1)),
            <= 7 => 1 << 3,
            <= 15 => 1 << 4,
            <= 31 => 1 << 5,
            <= 127 => 1 << 6,
            _ => 1 << 7,
        };
    }
}
