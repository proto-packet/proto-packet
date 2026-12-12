using System.Buffers;
using ProtoPacket.Bench.Model;
using ProtoPacket.Bench.PpMessage.Small_;
using static ProtoPacket.Bench.Model.Checksum;

namespace ProtoPacket.Bench.Cases.Message;

/// <summary>
/// The small dataset, as a message.
/// </summary>
internal sealed class SmallMessage(SmallData data) : Case<SmallData, Small, SmallRef, SmallCodec>(data, "message", Native(data))
{
    /// <inheritdoc/>
    protected override Small ToNative(SmallData data)
    {
        return Native(data);
    }

    /// <inheritdoc/>
    protected override void WriteBuilder(SmallData data, IBufferWriter<byte> buffer)
    {
        new SmallBuilder
        {
            Id = data.Id,
            UserId = data.UserId,
            Created = new Millitime(data.Created),
            Name = data.Name,
            Email = data.Email,
            Role = (Role)data.Role,
            Active = data.Active,
            Age = data.Age,
        }.Encode(buffer);
    }

    /// <inheritdoc/>
    protected override ulong Sum(SmallRef small)
    {
        ulong h = Seed;
        h = Mix(h, small.Id ?? 0);
        h = Mix(h, small.UserId ?? 0);
        h = Mix(h, (ulong)(small.Created?.Milliseconds ?? 0));
        h = MixText(h, small.Name);
        h = MixText(h, small.Email);
        h = Mix(h, (ulong)(small.Role ?? 0));
        h = Mix(h, small.Active == true ? 1UL : 0UL);
        return MixOption(h, small.Age);
    }

    /// <inheritdoc/>
    protected override ulong One(SmallRef small)
    {
        return (ulong)(small.Email?.Length ?? 0);
    }

    private static Small Native(SmallData data)
    {
        return new Small
        {
            Id = data.Id,
            UserId = data.UserId,
            Created = new Millitime(data.Created),
            Name = data.Name,
            Email = data.Email,
            Role = (Role)data.Role,
            Active = data.Active,
            Age = data.Age,
        };
    }
}
