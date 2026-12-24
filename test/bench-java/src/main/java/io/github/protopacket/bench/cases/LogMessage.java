package io.github.protopacket.bench.cases;

import io.github.protopacket.Mapped;
import io.github.protopacket.Source;
import io.github.protopacket.bench.model.Checksum;
import io.github.protopacket.bench.model.LogData;
import io.github.protopacket.bench.pp_message.log.Log;
import io.github.protopacket.bench.pp_message.log.LogBuilder;
import io.github.protopacket.bench.pp_message.log.LogEntry;
import io.github.protopacket.bench.pp_message.log.LogEntryBuilder;
import io.github.protopacket.bench.pp_message.log.LogEntryRef;
import io.github.protopacket.bench.pp_message.log.LogRef;
import io.github.protopacket.types.Millitime;

import java.util.List;

/** The {@code log} dataset, as messages. */
final class LogMessage extends Case<LogData, Log, LogRef> {

    /**
     * Creates the case.
     *
     * @param data the data
     */
    LogMessage(LogData data) {
        super(data, create(data), Log.CODEC, LogRef.VIEWER);
    }

    @Override
    Log toNative(LogData data) {
        return create(data);
    }

    @Override
    Source<Log> toBuilder(LogData data) {
        return new LogBuilder().withEntries(Mapped.list(data.entries(), LogMessage::entryBuilder));
    }

    @Override
    long sum(LogRef log) {
        List<LogEntryRef> entries = log.entries().orElseThrow();
        long h = Checksum.mix(Checksum.SEED, entries.size());
        for (LogEntryRef entry : entries) {
            h = Checksum.mix(h, entry.timestampMillis());
            h = Checksum.mixText(h, entry.address().orElseThrow());
            h = Checksum.mixText(h, entry.method().orElseThrow());
            h = Checksum.mixText(h, entry.path().orElseThrow());
            h = Checksum.mix(h, entry.statusOrDefault());
            h = Checksum.mix(h, entry.sizeOrDefault());
            h = Checksum.mixText(h, entry.userAgent().orElseThrow());
        }
        return h;
    }

    @Override
    long one(LogRef log) {
        List<LogEntryRef> entries = log.entries().orElseThrow();
        LogEntryRef entry = entries.get(Checksum.readIndex(entries.size()));
        return Checksum.mix(entry.statusOrDefault(), entry.path().orElseThrow().length());
    }

    /**
     * Creates the value of the data.
     *
     * @param data the data
     * @return the value
     */
    private static Log create(LogData data) {
        return new Log().withEntries(data.entries().stream().map(LogMessage::entry).toList());
    }

    /**
     * Creates the value of an entry.
     *
     * @param entry the entry
     * @return the value
     */
    private static LogEntry entry(LogData.Entry entry) {
        return new LogEntry()
                .withTimestamp(new Millitime(entry.timestamp()))
                .withAddress(entry.address())
                .withMethod(entry.method())
                .withPath(entry.path())
                .withStatus((short) entry.status())
                .withSize(entry.size())
                .withUserAgent(entry.userAgent());
    }

    /**
     * Creates the builder of an entry.
     *
     * @param entry the entry
     * @return the builder
     */
    private static LogEntryBuilder entryBuilder(LogData.Entry entry) {
        return new LogEntryBuilder()
                .withTimestamp(new Millitime(entry.timestamp()))
                .withAddress(entry.address())
                .withMethod(entry.method())
                .withPath(entry.path())
                .withStatus((short) entry.status())
                .withSize(entry.size())
                .withUserAgent(entry.userAgent());
    }
}
