using System;
using System.Buffers.Binary;
using System.Collections.Generic;
using System.Numerics;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// The encodings of the elements of lists and arrays.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>Fixed-size elements are back to back.</item>
/// <item>Bit elements are stored 8 to a byte, and a list ends with a 1 bit, like a bitset.</item>
/// <item>A list of other elements is its count, its end list, and then its elements.</item>
/// <item>An array of variable-size elements is its end list, and then its elements.</item>
/// <item>An array of elements of no size is no bytes.</item>
/// </list>
/// </remarks>
public static class Elements
{
    /// <summary>
    /// The size of the count of a list that stores it.
    /// </summary>
    public const int CountSize = 4;

    /// <summary>
    /// Writes the list of the <paramref name="values"/>.
    /// </summary>
    public static void WriteList<T, TCodec>(
        ref PacketWriter writer, ReadOnlySpan<T> values, int levels)
        where TCodec : IEncoder<T>
    {
        if (values.IsEmpty)
        {
            return;
        }
        if (TCodec.IsBit)
        {
            WriteBits<T, TCodec>(ref writer, values, true);
        }
        else if (TCodec.Size > 0)
        {
            WritePacked<T, TCodec>(ref writer, values, levels);
        }
        else
        {
            writer.WriteU32((uint)values.Length);
            WriteEnded<T, TCodec>(ref writer, values, levels);
        }
    }

    /// <summary>
    /// Writes the array of the <paramref name="values"/>.
    /// </summary>
    public static void WriteArray<T, TCodec>(
        ref PacketWriter writer, ReadOnlySpan<T> values, int levels)
        where TCodec : IEncoder<T>
    {
        if (TCodec.IsBit)
        {
            WriteBits<T, TCodec>(ref writer, values, false);
        }
        else if (TCodec.Size >= 0)
        {
            WritePacked<T, TCodec>(ref writer, values, levels);
        }
        else if (!values.IsEmpty)
        {
            WriteEnded<T, TCodec>(ref writer, values, levels);
        }
    }

    /// <summary>
    /// Reads the list of the <paramref name="source"/> into the empty <paramref name="target"/>.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't the one encoding of a list.</exception>
    public static void ReadList<T, TCodec>(ReadOnlySpan<byte> source, List<T> target, int levels)
        where TCodec : ICodec<T>
    {
        if (source.IsEmpty)
        {
            return;
        }
        if (TCodec.IsBit)
        {
            ReadBits<T, TCodec>(source, target);
        }
        else if (TCodec.Size > 0)
        {
            if (source.Length % TCodec.Size != 0)
            {
                throw new PacketException(PacketError.InvalidList);
            }
            CollectionsMarshal.SetCount(target, source.Length / TCodec.Size);
            ReadPacked<T, TCodec>(source, CollectionsMarshal.AsSpan(target), levels);
        }
        else
        {
            int count = Count(source);
            CollectionsMarshal.SetCount(target, count);
            ReadEnded<T, TCodec>(source[CountSize..], CollectionsMarshal.AsSpan(target), levels);
        }
    }

    /// <summary>
    /// Reads the array into the <paramref name="target"/>, which has its length.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't the one encoding of an array.</exception>
    public static void ReadArray<T, TCodec>(ReadOnlySpan<byte> source, Span<T> target, int levels)
        where TCodec : ICodec<T>
    {
        int count = target.Length;
        if (TCodec.IsBit)
        {
            Check.Exact(source, (int)(((long)count + 7) / 8));
            if (count % 8 != 0)
            {
                Check.UnusedBits(source[^1], count % 8);
            }
            for (int index = 0; index < count; index++)
            {
                target[index] = TCodec.FromBit((source[index >> 3] & (1 << (index & 7))) != 0);
            }
        }
        else if (TCodec.Size >= 0)
        {
            Check.Exact(source, (int)Math.Min((long)TCodec.Size * count, int.MaxValue));
            ReadPacked<T, TCodec>(source, target, levels);
        }
        else if (count == 0)
        {
            Check.Exact(source, 0);
        }
        else
        {
            ReadEnded<T, TCodec>(source, target, levels);
        }
    }

    /// <summary>
    /// Compares the elements in order, where a prefix is first.
    /// </summary>
    public static int Compare<T, TCodec>(ReadOnlySpan<T> x, ReadOnlySpan<T> y)
        where TCodec : ICodec<T>
    {
        int count = Math.Min(x.Length, y.Length);
        for (int index = 0; index < count; index++)
        {
            int order = TCodec.Compare(x[index], y[index]);
            if (order != 0)
            {
                return order;
            }
        }
        return x.Length.CompareTo(y.Length);
    }

    /// <summary>
    /// Checks if the elements are equal.
    /// </summary>
    public static bool AreEqual<T, TCodec>(ReadOnlySpan<T> x, ReadOnlySpan<T> y)
        where TCodec : ICodec<T>
    {
        if (x.Length != y.Length)
        {
            return false;
        }
        for (int index = 0; index < x.Length; index++)
        {
            if (!TCodec.AreEqual(x[index], y[index]))
            {
                return false;
            }
        }
        return true;
    }

    /// <summary>
    /// Gets the hash code of the elements.
    /// </summary>
    public static int Hash<T, TCodec>(ReadOnlySpan<T> values)
        where TCodec : ICodec<T>
    {
        HashCode hash = default;
        hash.Add(values.Length);
        foreach (T value in values)
        {
            hash.Add(TCodec.Hash(value));
        }
        return hash.ToHashCode();
    }

    /// <summary>
    /// Writes the JSON list of the <paramref name="values"/>.
    /// </summary>
    public static void WriteJson<T, TCodec>(JsonWriter writer, ReadOnlySpan<T> values, int levels)
        where TCodec : ICodec<T>
    {
        writer.StartArray();
        foreach (T value in values)
        {
            TCodec.WriteJson(writer, value, levels);
        }
        writer.EndArray();
    }

    /// <summary>
    /// Reads the JSON list of the <paramref name="reader"/> into the <paramref name="target"/>.
    /// </summary>
    public static void ReadJson<T, TCodec>(ref Utf8JsonReader reader, List<T> target, int levels)
        where TCodec : ICodec<T>
    {
        JsonRead.StartArray(ref reader);
        while (JsonRead.NextElement(ref reader))
        {
            target.Add(TCodec.ReadJson(ref reader, levels));
        }
    }

    /// <summary>
    /// Checks if the <paramref name="values"/> are strictly increasing, or else sorts them.
    /// </summary>
    /// <exception cref="PacketException">Two values are equal.</exception>
    public static void Order<T, TCodec>(Span<T> values, PacketError error)
        where TCodec : ICodec<T>
    {
        if (IsStrictlyIncreasing<T, TCodec>(values))
        {
            return;
        }
        values.Sort(new CodecComparer<T, TCodec>());
        if (!IsStrictlyIncreasing<T, TCodec>(values))
        {
            throw new PacketException(error);
        }
    }

    /// <summary>
    /// Checks if the keys are strictly increasing, or else sorts them and their values.
    /// </summary>
    /// <exception cref="PacketException">Two keys are equal.</exception>
    public static void Order<TKey, TValue, TKeyCodec>(Span<TKey> keys, Span<TValue> values)
        where TKeyCodec : ICodec<TKey>
    {
        if (IsStrictlyIncreasing<TKey, TKeyCodec>(keys))
        {
            return;
        }
        keys.Sort(values, new CodecComparer<TKey, TKeyCodec>());
        if (!IsStrictlyIncreasing<TKey, TKeyCodec>(keys))
        {
            throw new PacketException(PacketError.InvalidMap);
        }
    }

    /// <summary>
    /// Checks if the <paramref name="values"/> are strictly increasing.
    /// </summary>
    public static bool IsStrictlyIncreasing<T, TCodec>(ReadOnlySpan<T> values)
        where TCodec : ICodec<T>
    {
        for (int index = 1; index < values.Length; index++)
        {
            if (TCodec.Compare(values[index - 1], values[index]) >= 0)
            {
                return false;
            }
        }
        return true;
    }

    /// <summary>
    /// Validates the list of the <paramref name="source"/>, which is read like <see cref="ReadList"/>.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't the one encoding of a list.</exception>
    public static void ValidateList<T, TRef, TCodec>(ReadOnlySpan<byte> source, int levels)
        where TCodec : IRefCodec<T, TRef>
    {
        if (source.IsEmpty)
        {
            return;
        }
        if (TCodec.IsBit)
        {
            BitCount(source);
        }
        else if (TCodec.Size > 0)
        {
            if (source.Length % TCodec.Size != 0)
            {
                throw new PacketException(PacketError.InvalidList);
            }
            ValidatePacked<T, TRef, TCodec>(source, source.Length / TCodec.Size, levels);
        }
        else
        {
            int count = Count(source);
            ValidateEnded<T, TRef, TCodec>(source[CountSize..], count, levels);
        }
    }

    /// <summary>
    /// Validates the array of the <paramref name="count"/> of elements, read like <see cref="ReadArray"/>.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't the one encoding of an array.</exception>
    public static void ValidateArray<T, TRef, TCodec>(
        ReadOnlySpan<byte> source, int count, int levels)
        where TCodec : IRefCodec<T, TRef>
    {
        if (TCodec.IsBit)
        {
            Check.Exact(source, (int)(((long)count + 7) / 8));
            if (count % 8 != 0)
            {
                Check.UnusedBits(source[^1], count % 8);
            }
        }
        else if (TCodec.Size >= 0)
        {
            Check.Exact(source, (int)Math.Min((long)TCodec.Size * count, int.MaxValue));
            ValidatePacked<T, TRef, TCodec>(source, count, levels);
        }
        else if (count == 0)
        {
            Check.Exact(source, 0);
        }
        else
        {
            ValidateEnded<T, TRef, TCodec>(source, count, levels);
        }
    }

    /// <summary>
    /// Gets the count of the elements of a valid list, of elements of the <typeparamref name="TCodec"/>.
    /// </summary>
    internal static int ListCount<T, TCodec>(ReadOnlySpan<byte> source)
        where TCodec : ICodec<T>
    {
        if (source.IsEmpty)
        {
            return 0;
        }
        if (TCodec.IsBit)
        {
            return BitCount(source);
        }
        if (TCodec.Size > 0)
        {
            return source.Length / TCodec.Size;
        }
        return (int)BinaryPrimitives.ReadUInt32LittleEndian(source);
    }

    /// <summary>
    /// Gets the count of the bits of a list of bit elements, which end with a 1 bit.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't the one encoding of the bits.</exception>
    private static int BitCount(ReadOnlySpan<byte> source)
    {
        byte last = source[^1];
        if (last == 0 || (source.Length == 1 && last == 1))
        {
            throw new PacketException(PacketError.InvalidBitPadding);
        }
        long count = (source.Length - 1) * 8L + 31 - BitOperations.LeadingZeroCount(last);
        if (count > Array.MaxLength)
        {
            throw new PacketException(PacketError.TooLarge);
        }
        return (int)count;
    }

    /// <summary>
    /// Validates the fixed-size elements of the <paramref name="source"/>, like <see cref="ReadPacked"/>.
    /// </summary>
    private static void ValidatePacked<T, TRef, TCodec>(
        ReadOnlySpan<byte> source, int count, int levels)
        where TCodec : IRefCodec<T, TRef>
    {
        if (IsPlain<T, TCodec>())
        {
            return;
        }
        int size = TCodec.Size;
        for (int index = 0; index < count; index++)
        {
            TCodec.Validate(source.Slice(index * size, size), levels);
        }
    }

    /// <summary>
    /// Validates the end list and the elements of the <paramref name="source"/>.
    /// </summary>
    private static void ValidateEnded<T, TRef, TCodec>(
        ReadOnlySpan<byte> source, int count, int levels)
        where TCodec : IRefCodec<T, TRef>
    {
        Ends.Validate(source, count);
        for (int index = 0; index < count; index++)
        {
            TCodec.Validate(Ends.Value(source, count, index), levels);
        }
    }

    /// <summary>
    /// Gets the stored count of a list, which is at least 1 and leaves room for its end list.
    /// </summary>
    private static int Count(ReadOnlySpan<byte> source)
    {
        Check.AtLeast(source, CountSize);
        uint count = BinaryPrimitives.ReadUInt32LittleEndian(source);
        if (count == 0)
        {
            throw new PacketException(PacketError.InvalidList);
        }
        long ends = Codec.EndSize * ((long)count - 1);
        if (ends > source.Length - CountSize)
        {
            throw PacketException.TooShort(
                (int)Math.Min(ends, int.MaxValue), source.Length - CountSize);
        }
        return (int)count;
    }

    /// <summary>
    /// Writes the bits of the <paramref name="values"/>, then a 1 bit if <paramref name="marker"/>.
    /// </summary>
    private static void WriteBits<T, TCodec>(
        ref PacketWriter writer, ReadOnlySpan<T> values, bool marker)
        where TCodec : IEncoder<T>
    {
        int count = values.Length;
        int length = marker ? (count >> 3) + 1 : (int)(((long)count + 7) >> 3);
        Span<byte> target = writer.Reserve(length);
        target.Clear();
        for (int index = 0; index < count; index++)
        {
            if (TCodec.ToBit(values[index]))
            {
                target[index >> 3] |= (byte)(1 << (index & 7));
            }
        }
        if (marker)
        {
            target[count >> 3] |= (byte)(1 << (count & 7));
        }
    }

    /// <summary>
    /// Reads the bits of a list of bit elements, which end with a 1 bit.
    /// </summary>
    private static void ReadBits<T, TCodec>(ReadOnlySpan<byte> source, List<T> target)
        where TCodec : ICodec<T>
    {
        CollectionsMarshal.SetCount(target, BitCount(source));
        Span<T> values = CollectionsMarshal.AsSpan(target);
        for (int index = 0; index < values.Length; index++)
        {
            values[index] = TCodec.FromBit((source[index >> 3] & (1 << (index & 7))) != 0);
        }
    }

    /// <summary>
    /// Writes the fixed-size <paramref name="values"/> back to back.
    /// </summary>
    private static void WritePacked<T, TCodec>(
        ref PacketWriter writer, ReadOnlySpan<T> values, int levels)
        where TCodec : IEncoder<T>
    {
        if (IsPlain<T, TCodec>())
        {
            ref byte first = ref Unsafe.As<T, byte>(ref MemoryMarshal.GetReference(values));
            int length = checked(values.Length * TCodec.Size);
            writer.WriteBytes(MemoryMarshal.CreateReadOnlySpan(ref first, length));
            return;
        }
        foreach (T value in values)
        {
            TCodec.Write(ref writer, value, levels);
        }
    }

    /// <summary>
    /// Reads the fixed-size values of the <paramref name="source"/>, which has their exact length.
    /// </summary>
    private static void ReadPacked<T, TCodec>(ReadOnlySpan<byte> source, Span<T> target, int levels)
        where TCodec : ICodec<T>
    {
        if (IsPlain<T, TCodec>())
        {
            ref byte first = ref Unsafe.As<T, byte>(ref MemoryMarshal.GetReference(target));
            source.CopyTo(MemoryMarshal.CreateSpan(ref first, source.Length));
            return;
        }
        int size = TCodec.Size;
        for (int index = 0; index < target.Length; index++)
        {
            target[index] = TCodec.Read(source.Slice(index * size, size), levels);
        }
    }

    /// <summary>
    /// Writes the end list of the <paramref name="values"/> and then the values.
    /// </summary>
    private static void WriteEnded<T, TCodec>(
        ref PacketWriter writer, ReadOnlySpan<T> values, int levels)
        where TCodec : IEncoder<T>
    {
        int ends = writer.Position;
        writer.WriteZeros(Ends.Size(values.Length));
        for (int index = 0; index < values.Length; index++)
        {
            TCodec.Write(ref writer, values[index], levels);
            if (index + 1 < values.Length)
            {
                writer.SetEnd(ends, index);
            }
        }
    }

    /// <summary>
    /// Reads the values of the <paramref name="source"/>, which starts with their end list.
    /// </summary>
    private static void ReadEnded<T, TCodec>(ReadOnlySpan<byte> source, Span<T> target, int levels)
        where TCodec : ICodec<T>
    {
        Ends.Validate(source, target.Length);
        for (int index = 0; index < target.Length; index++)
        {
            target[index] = TCodec.Read(Ends.Value(source, target.Length, index), levels);
        }
    }

    /// <summary>
    /// Checks if the values are copied as the bytes in their memory.
    /// </summary>
    private static bool IsPlain<T, TCodec>()
        where TCodec : IEncoder<T>
    {
        return TCodec.IsPlain
            && !RuntimeHelpers.IsReferenceOrContainsReferences<T>()
            && Unsafe.SizeOf<T>() == TCodec.Size;
    }
}
