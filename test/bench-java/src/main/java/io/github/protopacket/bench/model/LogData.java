package io.github.protopacket.bench.model;

import java.util.ArrayList;
import java.util.List;

/**
 * An HTTP log, which is a list of records with short strings.
 *
 * @param entries the entries of the log
 */
public record LogData(List<Entry> entries) implements Dataset {

    /** The HTTP methods of the entries. */
    private static final String[] METHODS = {"GET", "GET", "GET", "POST", "DELETE"};

    /** The parts of the API in the paths of the entries. */
    private static final String[] AREAS = {
        "users", "orders", "items", "sessions", "search", "reports"
    };

    /** The HTTP statuses of the entries. */
    private static final Integer[] STATUSES = {200, 200, 200, 200, 201, 304, 404, 500};

    /** The user agents of the entries. */
    private static final String[] AGENTS = {
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)"
                + " Version/17.4 Safari/605.1.15",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko)"
                + " Chrome/124.0.0.0 Safari/537.36",
        "Mozilla/5.0 (X11; Linux x86_64; rv:125.0) Gecko/20100101 Firefox/125.0",
        "curl/8.7.1",
        "okhttp/4.12.0",
    };

    /**
     * An entry of the log.
     *
     * @param timestamp when it was, in milliseconds
     * @param address the IP address
     * @param method the HTTP method
     * @param path the path
     * @param status the HTTP status
     * @param size the number of bytes
     * @param userAgent the user agent
     */
    public record Entry(
            long timestamp,
            String address,
            String method,
            String path,
            int status,
            int size,
            String userAgent) {}

    /**
     * Creates the dataset.
     *
     * @param count the number of entries
     * @return the dataset
     */
    public static LogData create(int count) {
        Rng rng = new Rng(0x9E37_79B9_7F4A_7C15L);
        long timestamp = 1_763_424_000_000L;
        List<Entry> entries = new ArrayList<>(count);
        for (int index = 0; index < count; index++) {
            timestamp += rng.below(250);
            String address = 10 + rng.below(200) + "." + rng.below(256) + "." + rng.below(256);
            address += "." + (1 + rng.below(254));
            String method = rng.pick(METHODS);
            String path = "/api/v" + (1 + rng.below(3)) + "/" + rng.pick(AREAS);
            path += "/" + rng.below(1_000_000);
            int status = rng.pick(STATUSES);
            int size = rng.below(250_000);
            entries.add(
                    new Entry(timestamp, address, method, path, status, size, rng.pick(AGENTS)));
        }
        return new LogData(entries);
    }

    @Override
    public long checksum() {
        long h = Checksum.mix(Checksum.SEED, this.entries.size());
        for (Entry entry : this.entries) {
            h = Checksum.mix(h, entry.timestamp());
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
    public long readOne() {
        Entry entry = this.entries.get(Checksum.readIndex(this.entries.size()));
        return Checksum.mix(entry.status(), entry.path().length());
    }
}
