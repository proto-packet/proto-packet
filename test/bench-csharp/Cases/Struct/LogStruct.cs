using System.Buffers;
using System.Linq;
using ProtoPacket.Bench.Model;
using ProtoPacket.Bench.PpStruct.Log_;
using static ProtoPacket.Bench.Model.Checksum;

namespace ProtoPacket.Bench.Cases.Struct;

/// <summary>
/// The log dataset, as a struct of structs.
/// </summary>
internal sealed class LogStruct(LogData data) : Case<LogData, Log, LogRef, LogCodec>(data, "struct", Native(data))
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
        ListRef<LogEntry, LogEntryRef, LogEntryCodec> entries = log.Entries;
        ulong h = Mix(Seed, (ulong)entries.Count);
        foreach (LogEntryRef entry in entries)
        {
            h = Mix(h, (ulong)entry.Timestamp.Milliseconds);
            h = MixText(h, entry.Address);
            h = MixText(h, entry.Method);
            h = MixText(h, entry.Path);
            h = Mix(h, entry.Status);
            h = Mix(h, entry.Size);
            h = MixText(h, entry.UserAgent);
        }
        return h;
    }

    /// <inheritdoc/>
    protected override ulong One(LogRef log)
    {
        ListRef<LogEntry, LogEntryRef, LogEntryCodec> entries = log.Entries;
        LogEntryRef entry = entries[ReadIndex(entries.Count)];
        return Mix(entry.Status, (ulong)entry.Path.Length);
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
