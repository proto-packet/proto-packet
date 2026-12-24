package io.github.protopacket.bench.cases;

import io.github.protopacket.Mapped;
import io.github.protopacket.Source;
import io.github.protopacket.bench.model.Checksum;
import io.github.protopacket.bench.model.LogData;
import io.github.protopacket.bench.pp_struct.log.Log;
import io.github.protopacket.bench.pp_struct.log.LogBuilder;
import io.github.protopacket.bench.pp_struct.log.LogEntry;
import io.github.protopacket.bench.pp_struct.log.LogEntryBuilder;
import io.github.protopacket.bench.pp_struct.log.LogEntryRef;
import io.github.protopacket.bench.pp_struct.log.LogRef;
import io.github.protopacket.types.Millitime;

import java.util.List;

/** The {@code log} dataset, as structs. */
final class LogStruct extends Case<LogData, Log, LogRef> {

    /**
     * Creates the case.
     *
     * @param data the data
     */
    LogStruct(LogData data) {
        super(data, create(data), Log.CODEC, LogRef.VIEWER);
    }

    @Override
    Log toNative(LogData data) {
        return create(data);
    }

    @Override
    Source<Log> toBuilder(LogData data) {
        return new LogBuilder(Mapped.list(data.entries(), LogStruct::entryBuilder));
    }

    @Override
    long sum(LogRef log) {
        List<LogEntryRef> entries = log.entries();
        long h = Checksum.mix(Checksum.SEED, entries.size());
        for (LogEntryRef entry : entries) {
            h = Checksum.mix(h, entry.timestampMillis());
            h = Checksum.mixText(h, entry.address());
            h = Checksum.mixText(h, entry.method());
            h = Checksum.mixText(h, entry.path());
            h = Checksum.mix(h, entry.status());
            h = Checksum.mix(h, entry.size());
            h = Checksum.mixText(h, entry.userAgent());
        }
        return h;
    }

    @Override
    long one(LogRef log) {
        List<LogEntryRef> entries = log.entries();
        LogEntryRef entry = entries.get(Checksum.readIndex(entries.size()));
        return Checksum.mix(entry.status(), entry.path().length());
    }

    /**
     * Creates the value of the data.
     *
     * @param data the data
     * @return the value
     */
    private static Log create(LogData data) {
        return new Log(data.entries().stream().map(LogStruct::entry).toList());
    }

    /**
     * Creates the value of an entry.
     *
     * @param entry the entry
     * @return the value
     */
    private static LogEntry entry(LogData.Entry entry) {
        return new LogEntry(
                new Millitime(entry.timestamp()),
                entry.address(),
                entry.method(),
                entry.path(),
                (short) entry.status(),
                entry.size(),
                entry.userAgent());
    }

    /**
     * Creates the builder of an entry.
     *
     * @param entry the entry
     * @return the builder
     */
    private static LogEntryBuilder entryBuilder(LogData.Entry entry) {
        return new LogEntryBuilder(
                new Millitime(entry.timestamp()),
                entry.address(),
                entry.method(),
                entry.path(),
                (short) entry.status(),
                entry.size(),
                entry.userAgent());
    }
}
