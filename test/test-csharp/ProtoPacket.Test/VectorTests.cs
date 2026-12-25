using System;
using ProtoPacket.Codecs;
using ProtoPacket.Test.Tests.Support;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the generated code with the vectors every language shares.
/// </summary>
public class VectorTests
{
    /// <summary>
    /// Gets each vector.
    /// </summary>
    public static TheoryData<string, string, string> Vectors => Support.Vectors.All();

    /// <summary>
    /// Checks that the bytes decode to the JSON, and that both encode to the bytes.
    /// </summary>
    [Theory]
    [MemberData(nameof(Vectors))]
    public void DecodesAndEncodes(string type, string json, string hex)
    {
        SchemaTypes.Call(typeof(VectorTests), nameof(Check), type, json, hex);
    }

    /// <summary>
    /// Checks that a change of the bytes fails to decode, or decodes to a value that encodes to it.
    /// </summary>
    /// <remarks>
    /// The changes flip each bit, cut the bytes short at each length and add a 0 byte.
    /// </remarks>
    [Theory]
    [MemberData(nameof(Vectors))]
    public void HasOneEncoding(string type, string json, string hex)
    {
        _ = json;
        byte[] bytes = Convert.FromHexString(hex);
        SchemaTypes.Call(typeof(VectorTests), nameof(CheckOneEncoding), type, bytes);
    }

    /// <summary>
    /// Gets each vector of bytes that no reader takes.
    /// </summary>
    public static TheoryData<string, string, string> InvalidVectors => Support.Vectors.Invalid();

    /// <summary>
    /// Checks that the bytes fail to decode and to make a ref, with the error of the vector.
    /// </summary>
    [Theory]
    [MemberData(nameof(InvalidVectors))]
    public void RejectsInvalidBytes(string type, string hex, string error)
    {
        byte[] bytes = Convert.FromHexString(hex);
        SchemaTypes.CallWithRef(typeof(VectorTests), nameof(CheckInvalid), type, bytes, error);
    }

    /// <summary>
    /// Gets each vector of a JSON text.
    /// </summary>
    public static TheoryData<string, string?, string?> JsonVectors => Support.Vectors.Json();

    /// <summary>
    /// Checks that the text reads to a value that encodes to the bytes, or that one has no other.
    /// </summary>
    [Theory]
    [MemberData(nameof(JsonVectors))]
    public void ReadsJsonAlike(string type, string? json, string? hex)
    {
        SchemaTypes.Call(typeof(VectorTests), nameof(CheckJson), type, json, hex);
    }

    private static void CheckJson<T, TCodec>(string? json, string? hex)
        where TCodec : ICodec<T>
    {
        if (json is null)
        {
            T value = Packet.Decode<T, TCodec>(Convert.FromHexString(hex!));
            Assert.Equal(PacketError.TooLarge, Assert.Throws<PacketException>(
                () => Packet.ToJson<T, TCodec>(value)).Reason);
            return;
        }
        if (hex is null)
        {
            Assert.Throws<PacketException>(() => Packet.FromJson<T, TCodec>(json));
            return;
        }
        T read = Packet.FromJson<T, TCodec>(json);
        Assert.Equal(hex, Convert.ToHexStringLower(Packet.Encode<T, TCodec>(read)));
    }

    private static void CheckInvalid<T, TRef, TCodec>(byte[] bytes, string error)
        where TCodec : IRefCodec<T, TRef>
    {
        PacketError expected = Enum.Parse<PacketError>(error);
        Assert.Equal(expected, Assert.Throws<PacketException>(
            () => Packet.Decode<T, TCodec>(bytes)).Reason);
        Assert.Equal(expected, Assert.Throws<PacketException>(
            () => Packet.Ref<T, TRef, TCodec>(bytes)).Reason);
    }

    private static void Check<T, TCodec>(string json, string hex)
        where TCodec : ICodec<T>
    {
        T decoded = Packet.Decode<T, TCodec>(Convert.FromHexString(hex));
        Assert.Equal(json, Packet.ToJson<T, TCodec>(decoded));
        Assert.Equal(hex, Convert.ToHexStringLower(Packet.Encode<T, TCodec>(decoded)));
        T read = Packet.FromJson<T, TCodec>(json);
        Assert.Equal(hex, Convert.ToHexStringLower(Packet.Encode<T, TCodec>(read)));
        Assert.True(TCodec.AreEqual(decoded, read));
        Assert.Equal(TCodec.Hash(decoded), TCodec.Hash(read));
        Assert.Equal(0, TCodec.Compare(decoded, read));
    }

    private static void CheckOneEncoding<T, TCodec>(byte[] bytes)
        where TCodec : ICodec<T>
    {
        for (int offset = 0; offset < bytes.Length; offset++)
        {
            for (int bit = 0; bit < 8; bit++)
            {
                byte[] changed = (byte[])bytes.Clone();
                changed[offset] ^= (byte)(1 << bit);
                CheckChange<T, TCodec>(changed);
            }
            CheckChange<T, TCodec>(bytes[..offset]);
        }
        CheckChange<T, TCodec>([.. bytes, 0]);
    }

    private static void CheckChange<T, TCodec>(byte[] changed)
        where TCodec : ICodec<T>
    {
        T decoded;
        try
        {
            decoded = Packet.Decode<T, TCodec>(changed);
        }
        catch (PacketException)
        {
            return;
        }
        byte[] encoded = Packet.Encode<T, TCodec>(decoded);
        Assert.Equal(Convert.ToHexStringLower(changed), Convert.ToHexStringLower(encoded));
    }
}
