using System.Buffers;
using System.Linq;
using ProtoPacket.Bench.Model;
using ProtoPacket.Bench.PpMessage.Log_;
using static ProtoPacket.Bench.Model.Checksum;

namespace ProtoPacket.Bench.Cases.Message;

/// <summary>
/// The log dataset, as a message of messages.
/// </summary>
internal sealed class LogMessage(LogData data) : Case<LogData, Log, LogRef, LogCodec>(data, "message", Native(data))
{
    /// <inheritdoc/>
    protected override Log ToNative(LogData data)
    {
        return Native(data);
    }

    /// <inheritdoc/>
    protected override void WriteBuilder(LogData data, IBufferWriter<byte> buffer)
    {
        new LogBuilder
        {
            Entries = BuildList<LogEntryBuilder, LogEntryBuilder>.Map(data.Entries, static entry => new LogEntryBuilder
            {
                Timestamp = new Millitime(entry.Timestamp),
                Address = entry.Address,
                Method = entry.Method,
                Path = entry.Path,
                Status = entry.Status,
                Size = entry.Size,
                UserAgent = entry.UserAgent,
            }),
        }.Encode(buffer);
    }

    /// <inheritdoc/>
    protected override ulong Sum(LogRef log)
    {
        if (log.Entries is not { } entries)
        {
            return Mix(Seed, 0);
        }
        ulong h = Mix(Seed, (ulong)entries.Count);
        foreach (LogEntryRef entry in entries)
        {
            h = Mix(h, (ulong)(entry.Timestamp?.Milliseconds ?? 0));
            h = MixText(h, entry.Address);
            h = MixText(h, entry.Method);
            h = MixText(h, entry.Path);
            h = Mix(h, entry.Status ?? 0);
            h = Mix(h, entry.Size ?? 0);
            h = MixText(h, entry.UserAgent);
        }
        return h;
    }

    /// <inheritdoc/>
    protected override ulong One(LogRef log)
    {
        ListRef<LogEntry, LogEntryRef, LogEntryCodec> entries = log.Entries!.Value;
        LogEntryRef entry = entries[ReadIndex(entries.Count)];
        return Mix(entry.Status ?? 0, (ulong)(entry.Path?.Length ?? 0));
    }

    private static Log Native(LogData data)
    {
        return new Log
        {
            Entries =
            [
                .. data.Entries.Select(static entry => new LogEntry
                {
                    Timestamp = new Millitime(entry.Timestamp),
                    Address = entry.Address,
                    Method = entry.Method,
                    Path = entry.Path,
                    Status = entry.Status,
                    Size = entry.Size,
                    UserAgent = entry.UserAgent,
                }),
            ],
        };
    }
}
