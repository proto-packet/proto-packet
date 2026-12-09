using System;

namespace ProtoPacket.Codecs;

/// <summary>
/// The encodings of optional values that aren't fields of a struct or a message.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>An optional value is a presence byte of 0 or 1, and then the value or its absence.</item>
/// <item>An absent value is zeros of the size of the value, or no bytes if variable-size.</item>
/// <item>A value that is never zero has no presence byte, since zeros are never a value.</item>
/// </list>
/// </remarks>
public static class Optionals
{
    /// <summary>
    /// The presence byte of an absent value.
    /// </summary>
    public const byte Absent = 0;

    /// <summary>
    /// The presence byte of a present value.
    /// </summary>
    public const byte Present = 1;

    /// <summary>
    /// Gets the size of an optional value of the <typeparamref name="TCodec"/>.
    /// </summary>
    public static int Size<T, TCodec>()
        where TCodec : IEncoder<T>
    {
        if (TCodec.Size < 0)
        {
            return Codec.VariableSize;
        }
        return TCodec.IsNeverZero ? TCodec.Size : TCodec.Size + 1;
    }

    /// <summary>
    /// Writes the optional <paramref name="value"/>, which is absent unless it is present.
    /// </summary>
    public static void Write<T, TCodec>(
        ref PacketWriter writer, bool isPresent, T value, int levels)
        where TCodec : IEncoder<T>
    {
        if (!TCodec.IsNeverZero)
        {
            writer.WriteByte(isPresent ? Present : Absent);
        }
        WriteField<T, TCodec>(ref writer, isPresent, value, levels);
    }

    /// <summary>
    /// Reads an optional value. Returns <c>false</c> if it is absent.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't the one encoding of a value.</exception>
    public static bool Read<T, TCodec>(ReadOnlySpan<byte> source, int levels, out T value)
        where TCodec : ICodec<T>
    {
        value = default!;
        if (TCodec.IsNeverZero)
        {
            if (IsAbsent<T, TCodec>(source))
            {
                return false;
            }
            value = TCodec.Read(source, levels);
            return true;
        }
        bool isInvalid = source.IsEmpty || source[0] > Present;
        if (isInvalid || (source[0] == Absent && !IsAbsent<T, TCodec>(source[1..])))
        {
            throw new PacketException(PacketError.InvalidOptional);
        }
        if (source[0] == Absent)
        {
            return false;
        }
        value = TCodec.Read(source[1..], levels);
        return true;
    }

    /// <summary>
    /// Writes the optional <paramref name="value"/> of a field, whose presence is apart.
    /// </summary>
    public static void WriteField<T, TCodec>(
        ref PacketWriter writer, bool isPresent, T value, int levels)
        where TCodec : IEncoder<T>
    {
        if (isPresent)
        {
            TCodec.Write(ref writer, value, levels);
        }
        else if (TCodec.Size > 0)
        {
            writer.WriteZeros(TCodec.Size);
        }
    }

    /// <summary>
    /// Reads the optional value of a field, whose presence is stored apart.
    /// </summary>
    /// <returns><c>false</c> if it is absent.</returns>
    /// <exception cref="PacketException">The bytes aren't the one encoding.</exception>
    public static bool ReadField<T, TCodec>(
        ReadOnlySpan<byte> source, bool isPresent, int levels, out T value)
        where TCodec : ICodec<T>
    {
        value = default!;
        if (!isPresent)
        {
            Check.Absent(source, TCodec.Size);
            return false;
        }
        value = TCodec.Read(source, levels);
        return true;
    }

    /// <summary>
    /// Reads an optional <c>bool</c> of a struct, from its presence bit and its value bit.
    /// </summary>
    /// <exception cref="PacketException">The value bit of an absent value is 1.</exception>
    public static bool? ReadBit(bool isPresent, bool bit)
    {
        if (!isPresent && bit)
        {
            throw new PacketException(PacketError.InvalidOptional);
        }
        return isPresent ? bit : null;
    }

    /// <summary>
    /// Compares optional values, where an absent value is first.
    /// </summary>
    public static int Compare<T, TCodec>(bool isXPresent, T x, bool isYPresent, T y)
        where TCodec : ICodec<T>
    {
        if (isXPresent && isYPresent)
        {
            return TCodec.Compare(x, y);
        }
        return isXPresent.CompareTo(isYPresent);
    }

    /// <summary>
    /// Validates an optional value, which is read like <see cref="Read"/>.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't the one encoding of a value.</exception>
    public static void Validate<T, TRef, TCodec>(ReadOnlySpan<byte> source, int levels)
        where TCodec : IRefCodec<T, TRef>
    {
        if (TCodec.IsNeverZero)
        {
            if (!IsAbsent<T, TCodec>(source))
            {
                TCodec.Validate(source, levels);
            }
            return;
        }
        bool isInvalid = source.IsEmpty || source[0] > Present;
        if (isInvalid || (source[0] == Absent && !IsAbsent<T, TCodec>(source[1..])))
        {
            throw new PacketException(PacketError.InvalidOptional);
        }
        if (source[0] == Present)
        {
            TCodec.Validate(source[1..], levels);
        }
    }

    /// <summary>
    /// Reads the ref of a valid optional value. Returns <c>false</c> if it is absent.
    /// </summary>
    public static bool ReadRef<T, TRef, TCodec>(ReadOnlyMemory<byte> source, out TRef value)
        where TCodec : IRefCodec<T, TRef>
    {
        value = default!;
        if (TCodec.IsNeverZero)
        {
            if (IsAbsent<T, TCodec>(source.Span))
            {
                return false;
            }
            value = TCodec.ReadRef(source);
            return true;
        }
        if (source.Span[0] == Absent)
        {
            return false;
        }
        value = TCodec.ReadRef(source[1..]);
        return true;
    }

    /// <summary>
    /// Validates the optional value of a field, which is read like <see cref="ReadField"/>.
    /// </summary>
    /// <exception cref="PacketException">The bytes aren't the one encoding.</exception>
    public static void ValidateField<T, TRef, TCodec>(
        ReadOnlySpan<byte> source, bool isPresent, int levels)
        where TCodec : IRefCodec<T, TRef>
    {
        if (isPresent)
        {
            TCodec.Validate(source, levels);
        }
        else
        {
            Check.Absent(source, TCodec.Size);
        }
    }

    /// <summary>
    /// Checks if the <paramref name="source"/> is an absent value.
    /// </summary>
    private static bool IsAbsent<T, TCodec>(ReadOnlySpan<byte> source)
        where TCodec : ICodec<T>
    {
        return source.Length == Math.Max(TCodec.Size, 0) && !source.ContainsAnyExcept((byte)0);
    }
}
