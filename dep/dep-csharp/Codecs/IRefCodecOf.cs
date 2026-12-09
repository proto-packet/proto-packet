using System;
using System.Text.Json;

namespace ProtoPacket.Codecs;

/// <summary>
/// A ref codec of the values of the <typeparamref name="TCodec"/>, which it encodes and orders.
/// </summary>
/// <remarks>
/// A ref codec of this kind only adds <c>Validate</c> and <c>ReadRef</c>.
/// </remarks>
/// <typeparam name="T">The type of the values.</typeparam>
/// <typeparam name="TRef">The type of the refs.</typeparam>
/// <typeparam name="TCodec">The codec of the values.</typeparam>
public interface IRefCodecOf<T, TRef, TCodec> : IRefCodec<T, TRef>
    where TCodec : ICodec<T>
{
    /// <inheritdoc/>
    static int IEncoder<T>.Size => TCodec.Size;

    /// <inheritdoc/>
    static bool IEncoder<T>.IsBit => TCodec.IsBit;

    /// <inheritdoc/>
    static bool IEncoder<T>.IsNeverZero => TCodec.IsNeverZero;

    /// <inheritdoc/>
    static bool IEncoder<T>.IsPlain => TCodec.IsPlain;

    /// <inheritdoc/>
    static bool ICodec<T>.IsTextKey => TCodec.IsTextKey;

    /// <inheritdoc/>
    static void IEncoder<T>.Write(ref PacketWriter writer, T value, int levels)
    {
        TCodec.Write(ref writer, value, levels);
    }

    /// <inheritdoc/>
    static T ICodec<T>.Read(ReadOnlySpan<byte> source, int levels)
    {
        return TCodec.Read(source, levels);
    }

    /// <inheritdoc/>
    static int ICodec<T>.Compare(T x, T y)
    {
        return TCodec.Compare(x, y);
    }

    /// <inheritdoc/>
    static bool ICodec<T>.AreEqual(T x, T y)
    {
        return TCodec.AreEqual(x, y);
    }

    /// <inheritdoc/>
    static int ICodec<T>.Hash(T value)
    {
        return TCodec.Hash(value);
    }

    /// <inheritdoc/>
    static void ICodec<T>.WriteJson(JsonWriter writer, T value, int levels)
    {
        TCodec.WriteJson(writer, value, levels);
    }

    /// <inheritdoc/>
    static T ICodec<T>.ReadJson(ref Utf8JsonReader reader, int levels)
    {
        return TCodec.ReadJson(ref reader, levels);
    }

    /// <inheritdoc/>
    static bool IEncoder<T>.ToBit(T value)
    {
        return TCodec.ToBit(value);
    }

    /// <inheritdoc/>
    static T ICodec<T>.FromBit(bool bit)
    {
        return TCodec.FromBit(bit);
    }

    /// <inheritdoc/>
    static void ICodec<T>.WriteKey(JsonWriter writer, T value)
    {
        TCodec.WriteKey(writer, value);
    }

    /// <inheritdoc/>
    static T ICodec<T>.ReadKey(ReadOnlySpan<byte> key)
    {
        return TCodec.ReadKey(key);
    }
}
