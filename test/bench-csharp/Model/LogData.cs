using System;
using System.Collections.Generic;
using System.Globalization;
using static ProtoPacket.Bench.Model.Checksum;

namespace ProtoPacket.Bench.Model;

/// <summary>
/// An entry of an HTTP log.
/// </summary>
internal sealed record LogEntryData(
    long Timestamp,
    string Address,
    string Method,
    string Path,
    ushort Status,
    uint Size,
    string UserAgent);

/// <summary>
/// An HTTP log, which is a list of records with short strings.
/// </summary>
/// <param name="Entries">The entries of the log.</param>
internal sealed record LogData(List<LogEntryData> Entries) : IDataset
{
    private static readonly string[] Methods = ["GET", "GET", "GET", "POST", "DELETE"];
    private static readonly string[] Areas = ["users", "orders", "items", "sessions", "search", "reports"];
    private static readonly ushort[] Statuses = [200, 200, 200, 200, 201, 304, 404, 500];
    private static readonly string[] Agents =
    [
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4 Safari/605.1.15",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
        "Mozilla/5.0 (X11; Linux x86_64; rv:125.0) Gecko/20100101 Firefox/125.0",
        "curl/8.7.1",
        "okhttp/4.12.0",
    ];

    /// <inheritdoc/>
    public string Title => Entries.Count == 1 ? "log, 1 entry" : Invariant($"log, {Entries.Count:N0} entries");

    /// <summary>
    /// Creates the dataset of <paramref name="count"/> entries.
    /// </summary>
    public static LogData Create(int count)
    {
        Rng rng = new Rng(0x9E37_79B9_7F4A_7C15);
        long timestamp = 1_763_424_000_000;
        List<LogEntryData> entries = new List<LogEntryData>(count);
        for (int index = 0; index < count; index++)
        {
            timestamp += (long)rng.Below(250);
            string address = Invariant($"{10 + rng.Below(200)}.{rng.Below(256)}.{rng.Below(256)}.{1 + rng.Below(254)}");
            string method = rng.Pick(Methods);
            string path = Invariant($"/api/v{1 + rng.Below(3)}/{rng.Pick(Areas)}/{rng.Below(1_000_000)}");
            ushort status = rng.Pick(Statuses);
            uint size = (uint)rng.Below(250_000);
            entries.Add(new LogEntryData(timestamp, address, method, path, status, size, rng.Pick(Agents)));
        }
        return new LogData(entries);
    }

    /// <inheritdoc/>
    public ulong Checksum()
    {
        ulong h = Mix(Seed, (ulong)Entries.Count);
        foreach (LogEntryData entry in Entries)
        {
            h = Mix(h, (ulong)entry.Timestamp);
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
    public ulong ReadOne()
    {
        LogEntryData entry = Entries[ReadIndex(Entries.Count)];
        return Mix(entry.Status, (ulong)entry.Path.Length);
    }

    private static string Invariant(FormattableString text)
    {
        return text.ToString(CultureInfo.InvariantCulture);
    }
}
