using System;
using System.Collections.Generic;
using System.Reflection;
using ProtoPacket.Codecs;
using Xunit;

namespace ProtoPacket.Fuzz;

/// <summary>
/// The <c>json</c> target: any bytes as the JSON text of each struct, message and variant.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A value that is read must write JSON text that reads back the same, and writes the same text.</item>
/// <item>A value that is read and can be encoded must decode back the same.</item>
/// </list>
/// </remarks>
internal static class JsonTarget
{
    /// <summary>
    /// Gets the check of each type.
    /// </summary>
    public static Dictionary<string, Action<byte[]>> Checks()
    {
        MethodInfo check = typeof(JsonTarget).GetMethod(nameof(Check), BindingFlags.NonPublic | BindingFlags.Static)!;
        return Target.Checks(check);
    }

    private static void Check<T, TRef, TCodec>(byte[] json)
        where TCodec : IRefCodec<T, TRef>
    {
        T value;
        try
        {
            value = Packet.FromJson<T, TCodec>(json);
        }
        catch (PacketException)
        {
            return;
        }
        string text = Packet.ToJson<T, TCodec>(value);
        T read = Packet.FromJson<T, TCodec>(text);
        Assert.True(TCodec.AreEqual(value, read), text);
        Assert.Equal(text, Packet.ToJson<T, TCodec>(read));
        byte[] encoded;
        try
        {
            encoded = Packet.Encode<T, TCodec>(value);
        }
        catch (PacketException)
        {
            return;
        }
        T decoded = Packet.Decode<T, TCodec>(encoded);
        Assert.True(TCodec.AreEqual(value, decoded), text);
    }
}
