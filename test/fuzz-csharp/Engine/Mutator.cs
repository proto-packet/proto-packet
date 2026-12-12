using System;
using System.Buffers.Binary;
using System.Collections.Generic;

namespace ProtoPacket.Fuzz.Engine;

/// <summary>
/// Changes an input into a new one, with a few random changes on top of each other, like AFL's havoc stage.
/// </summary>
/// <param name="random">The source of the changes.</param>
/// <param name="dictionary">The tokens that are inserted, besides random bytes.</param>
internal sealed class Mutator(Random random, byte[][] dictionary)
{
    /// <summary>
    /// The numbers that often reach the edges of the code, as 1, 2, 4 and 8 bytes.
    /// </summary>
    private static readonly long[] Interesting =
    [
        0, 1, 2, 3, 4, 7, 8, 16, 32, 64, 100, 127, 128, 255, 256, 512, 1000, 1024, 4096, 32767, 32768,
        65535, 65536, int.MaxValue, -1, -2, -128, -129, -32768, int.MinValue, long.MaxValue, long.MinValue,
    ];

    /// <summary>
    /// Creates a new input from the <paramref name="input"/>, with the inputs of the <paramref name="corpus"/> to splice.
    /// </summary>
    /// <remarks>
    /// <list type="bullet">
    /// <item>The value is changed, and the line of the type is kept, or taken from another input 1 time in 8.</item>
    /// <item>The new value has at most <paramref name="maxLength"/> bytes.</item>
    /// </list>
    /// </remarks>
    public byte[] Mutate(byte[] input, IReadOnlyList<byte[]> corpus, int maxLength)
    {
        byte[] type = TypeLine(random.Next(8) == 0 ? corpus[random.Next(corpus.Count)] : input);
        List<byte> bytes = [.. Value(input)];
        int changes = 1 << random.Next(0, 5);
        for (int change = 0; change < changes; change++)
        {
            Change(bytes, corpus);
        }
        if (bytes.Count > maxLength)
        {
            bytes.RemoveRange(maxLength, bytes.Count - maxLength);
        }
        return [.. type, .. bytes];
    }

    /// <summary>
    /// Gets the line of the type of the <paramref name="input"/>, with its line feed.
    /// </summary>
    private static byte[] TypeLine(byte[] input)
    {
        return input[..(Array.IndexOf(input, (byte)'\n') + 1)];
    }

    /// <summary>
    /// Gets the value of the <paramref name="input"/>, after the line of its type.
    /// </summary>
    private static byte[] Value(byte[] input)
    {
        return input[(Array.IndexOf(input, (byte)'\n') + 1)..];
    }

    /// <summary>
    /// Makes one random change to the <paramref name="bytes"/>.
    /// </summary>
    private void Change(List<byte> bytes, IReadOnlyList<byte[]> corpus)
    {
        int kind = random.Next(0, bytes.Count == 0 ? 2 : 10);
        switch (kind)
        {
            case 0:
                Insert(bytes, RandomBytes(1 + random.Next(0, 8)));
                break;
            case 1:
                Insert(bytes, Pick(corpus, dictionary));
                break;
            case 2:
                bytes[random.Next(bytes.Count)] ^= (byte)(1 << random.Next(8));
                break;
            case 3:
                bytes[random.Next(bytes.Count)] = (byte)random.Next(256);
                break;
            case 4:
                SetNumber(bytes, Interesting[random.Next(Interesting.Length)]);
                break;
            case 5:
                AddNumber(bytes);
                break;
            case 6:
                Delete(bytes);
                break;
            case 7:
                Duplicate(bytes);
                break;
            case 8:
                Overwrite(bytes, Other(corpus));
                break;
            default:
                Splice(bytes, Other(corpus));
                break;
        }
    }

    /// <summary>
    /// Gets the value of a random input of the <paramref name="corpus"/>.
    /// </summary>
    private byte[] Other(IReadOnlyList<byte[]> corpus)
    {
        return Value(corpus[random.Next(corpus.Count)]);
    }

    /// <summary>
    /// Inserts the <paramref name="insert"/> bytes at a random index.
    /// </summary>
    private void Insert(List<byte> bytes, byte[] insert)
    {
        bytes.InsertRange(random.Next(bytes.Count + 1), insert);
    }

    /// <summary>
    /// Gets a token of the dictionary, or else a piece of an input of the corpus.
    /// </summary>
    private byte[] Pick(IReadOnlyList<byte[]> corpus, byte[][] tokens)
    {
        if (tokens.Length > 0 && random.Next(2) == 0)
        {
            return tokens[random.Next(tokens.Length)];
        }
        byte[] other = Other(corpus);
        int start = random.Next(other.Length + 1);
        return other[start..(start + random.Next(other.Length - start + 1))];
    }

    /// <summary>
    /// Sets a number of 1, 2, 4 or 8 bytes at a random index to the <paramref name="value"/>, in either byte order.
    /// </summary>
    private void SetNumber(List<byte> bytes, long value)
    {
        int width = 1 << random.Next(4);
        if (width > bytes.Count)
        {
            width = 1;
        }
        Span<byte> number = stackalloc byte[8];
        if (random.Next(2) == 0)
        {
            BinaryPrimitives.WriteInt64LittleEndian(number, value);
        }
        else
        {
            BinaryPrimitives.WriteInt64BigEndian(number, value << (64 - (8 * width)));
        }
        int index = random.Next(bytes.Count - width + 1);
        for (int offset = 0; offset < width; offset++)
        {
            bytes[index + offset] = number[offset];
        }
    }

    /// <summary>
    /// Adds a small number to a number of 1, 2 or 4 little-endian bytes at a random index.
    /// </summary>
    private void AddNumber(List<byte> bytes)
    {
        int width = Math.Min(1 << random.Next(3), bytes.Count);
        int index = random.Next(bytes.Count - width + 1);
        uint value = 0;
        for (int offset = width - 1; offset >= 0; offset--)
        {
            value = (value << 8) | bytes[index + offset];
        }
        value += (uint)(random.Next(-35, 36));
        for (int offset = 0; offset < width; offset++)
        {
            bytes[index + offset] = (byte)(value >> (8 * offset));
        }
    }

    /// <summary>
    /// Deletes a random range of bytes.
    /// </summary>
    private void Delete(List<byte> bytes)
    {
        int start = Start(bytes);
        bytes.RemoveRange(start, random.Next(Math.Min(16, bytes.Count - start) + 1));
    }

    /// <summary>
    /// Inserts a copy of a random range of the bytes at a random index.
    /// </summary>
    private void Duplicate(List<byte> bytes)
    {
        int start = Start(bytes);
        byte[] range = [.. bytes.GetRange(start, random.Next(Math.Min(32, bytes.Count - start) + 1))];
        Insert(bytes, range);
    }

    /// <summary>
    /// Overwrites a random range of the bytes with a range of the <paramref name="other"/> input.
    /// </summary>
    private void Overwrite(List<byte> bytes, byte[] other)
    {
        if (other.Length == 0)
        {
            return;
        }
        int from = random.Next(other.Length);
        int to = Start(bytes);
        int count = random.Next(Math.Min(other.Length - from, bytes.Count - to) + 1);
        for (int offset = 0; offset < count; offset++)
        {
            bytes[to + offset] = other[from + offset];
        }
    }

    /// <summary>
    /// Replaces the bytes after a random index with the bytes of the <paramref name="other"/> input after another one.
    /// </summary>
    private void Splice(List<byte> bytes, byte[] other)
    {
        int at = random.Next(bytes.Count + 1);
        int from = random.Next(other.Length + 1);
        bytes.RemoveRange(at, bytes.Count - at);
        bytes.AddRange(other.AsSpan(from));
    }

    /// <summary>
    /// Gets a random index of the bytes.
    /// </summary>
    private int Start(List<byte> bytes)
    {
        return random.Next(bytes.Count);
    }

    /// <summary>
    /// Gets <paramref name="count"/> random bytes.
    /// </summary>
    private byte[] RandomBytes(int count)
    {
        byte[] bytes = new byte[count];
        random.NextBytes(bytes);
        return bytes;
    }
}
