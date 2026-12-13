using System.Buffers;
using ProtoPacket.Bench.Model;
using ProtoPacket.Bench.PpMessage.Wide_;
using static ProtoPacket.Bench.Model.Checksum;

namespace ProtoPacket.Bench.Cases.Message;

/// <summary>
/// The wide dataset, as a message of 32 fields with the tag numbers 101 to 132.
/// </summary>
internal sealed class HighTagsMessage(WideData data) : Case<WideData, HighTags, HighTagsRef, HighTagsCodec>(data, "message", Native(data))
{
    /// <inheritdoc/>
    protected override HighTags ToNative(WideData data)
    {
        return Native(data);
    }

    /// <inheritdoc/>
    protected override void WriteBuilder(WideData data, IBufferWriter<byte> buffer)
    {
        uint?[] f = data.Fields;
        new HighTagsBuilder
        {
            F01 = f[0],
            F02 = f[1],
            F03 = f[2],
            F04 = f[3],
            F05 = f[4],
            F06 = f[5],
            F07 = f[6],
            F08 = f[7],
            F09 = f[8],
            F10 = f[9],
            F11 = f[10],
            F12 = f[11],
            F13 = f[12],
            F14 = f[13],
            F15 = f[14],
            F16 = f[15],
            F17 = f[16],
            F18 = f[17],
            F19 = f[18],
            F20 = f[19],
            F21 = f[20],
            F22 = f[21],
            F23 = f[22],
            F24 = f[23],
            F25 = f[24],
            F26 = f[25],
            F27 = f[26],
            F28 = f[27],
            F29 = f[28],
            F30 = f[29],
            F31 = f[30],
            F32 = f[31],
        }.Encode(buffer);
    }

    /// <inheritdoc/>
    protected override ulong Sum(HighTagsRef w)
    {
        return MixOptions(
            Seed,
            w.F01, w.F02, w.F03, w.F04, w.F05, w.F06, w.F07, w.F08, w.F09, w.F10, w.F11, w.F12, w.F13, w.F14, w.F15, w.F16,
            w.F17, w.F18, w.F19, w.F20, w.F21, w.F22, w.F23, w.F24, w.F25, w.F26, w.F27, w.F28, w.F29, w.F30, w.F31, w.F32);
    }

    /// <inheritdoc/>
    protected override ulong One(HighTagsRef highTags)
    {
        return highTags.F20 ?? 0;
    }

    private static HighTags Native(WideData data)
    {
        uint?[] f = data.Fields;
        return new HighTags
        {
            F01 = f[0],
            F02 = f[1],
            F03 = f[2],
            F04 = f[3],
            F05 = f[4],
            F06 = f[5],
            F07 = f[6],
            F08 = f[7],
            F09 = f[8],
            F10 = f[9],
            F11 = f[10],
            F12 = f[11],
            F13 = f[12],
            F14 = f[13],
            F15 = f[14],
            F16 = f[15],
            F17 = f[16],
            F18 = f[17],
            F19 = f[18],
            F20 = f[19],
            F21 = f[20],
            F22 = f[21],
            F23 = f[22],
            F24 = f[23],
            F25 = f[24],
            F26 = f[25],
            F27 = f[26],
            F28 = f[27],
            F29 = f[28],
            F30 = f[29],
            F31 = f[30],
            F32 = f[31],
        };
    }
}
