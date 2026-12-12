using System;
using System.Collections.Generic;
using System.Reflection;
using ProtoPacket.Codecs;
using ProtoPacket.Test.Tests.Support;
using Xunit;

namespace ProtoPacket.Fuzz;

/// <summary>
/// The <c>decode</c> target: any bytes as an encoding of each struct, message and variant.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>Bytes are valid to the validation of a ref when they decode, and not valid when they don't.</item>
/// <item>Bytes that are valid must read the same as a ref, a buffer and a native value.</item>
/// <item>Bytes that are valid must be the one encoding of their value, so each form encodes back to them.</item>
/// </list>
/// </remarks>
internal static class DecodeTarget
{
    /// <summary>
    /// Gets the check of each type.
    /// </summary>
    public static Dictionary<string, Action<byte[]>> Checks()
    {
        MethodInfo check = typeof(DecodeTarget).GetMethod(nameof(Check), BindingFlags.NonPublic | BindingFlags.Static)!;
        return Target.Checks(check);
    }

    private static void Check<T, TRef, TCodec>(byte[] bytes)
        where TCodec : IRefCodec<T, TRef>
    {
        T value;
        try
        {
            value = Packet.Decode<T, TCodec>(bytes);
        }
        catch (PacketException)
        {
            Assert.Throws<PacketException>(() => Packet.Validate<T, TRef, TCodec>(bytes));
            return;
        }
        string hex = Forms.Hex(bytes);
        TRef reference = Packet.Ref<T, TRef, TCodec>(bytes);
        Forms.AssertRef(value, reference, typeof(T).Name);
        Assert.Equal(hex, Forms.Hex(Packet.Encode<T, TCodec>(value)));
        Assert.Equal(hex, Forms.Hex((byte[])Forms.Call(reference!, "Encode")));
        object buf = Bufs<T>.Create(bytes);
        Assert.Equal(hex, Forms.Hex((byte[])Forms.Call(buf, "Encode")));
        Forms.AssertView(value, buf, typeof(T).Name);
        T again = Packet.Decode<T, TCodec>(bytes);
        Assert.True(TCodec.AreEqual(value, again));
        Assert.Equal(0, TCodec.Compare(value, again));
        Assert.Equal(TCodec.Hash(value), TCodec.Hash(again));
    }

    /// <summary>
    /// The <c>Create</c> function of the buffer of each type.
    /// </summary>
    private static class Bufs<T>
    {
        public static readonly Forms.CreateBuf Create = Forms.BufCreator(SchemaTypes.Form(typeof(T), "Buf"));
    }
}
