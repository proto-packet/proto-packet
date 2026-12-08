package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.PacketEnum;
import io.github.protopacket.Writer;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;
import io.github.protopacket.json.JsonWriter;

import java.util.Arrays;
import java.util.HashMap;
import java.util.Map;
import java.util.function.IntFunction;

/**
 * The codec of a generated enum, which finds its cases by tag number and by name.
 *
 * @param <T> the enum
 */
public final class EnumCodec<T extends PacketEnum> implements Codec<T> {

    /** The largest tag number. */
    private static final int MAX_TAG_NUMBER = 0xFFFF;

    /** The known cases, at their tag numbers. */
    private final T[] byTagNumber;

    /** The known cases, by their names in the schema. */
    private final Map<String, T> byName;

    /** The constructor of an unrecognized case. */
    private final IntFunction<T> unrecognized;

    /**
     * Creates the codec of an enum.
     *
     * @param known the known cases
     * @param unrecognized the constructor of an unrecognized case
     */
    public EnumCodec(T[] known, IntFunction<T> unrecognized) {
        int last = 0;
        for (T value : known) {
            last = Math.max(last, value.tagNumber());
        }
        this.byTagNumber = Arrays.copyOf(known, last + 1);
        Arrays.fill(this.byTagNumber, null);
        this.byName = new HashMap<>();
        for (T value : known) {
            this.byTagNumber[value.tagNumber()] = value;
            this.byName.put(value.caseName(), value);
        }
        this.unrecognized = unrecognized;
    }

    //
    // Cases
    //

    /**
     * Gets the case with a tag number.
     *
     * @param tagNumber the tag number
     * @return the known case, or an unrecognized case
     * @throws IllegalArgumentException if the tag number is not from 1 to 65535
     */
    public T of(int tagNumber) {
        T known = this.known(tagNumber);
        if (known != null) {
            return known;
        }
        checkTagNumber(tagNumber);
        return this.unrecognized.apply(tagNumber);
    }

    /**
     * Checks a tag number is one of an unrecognized case.
     *
     * @param tagNumber the tag number
     * @throws IllegalArgumentException if the tag number is not from 1 to 65535, or is known
     */
    public void checkUnrecognized(int tagNumber) {
        checkTagNumber(tagNumber);
        if (this.known(tagNumber) != null) {
            throw new IllegalArgumentException("a known tag number: " + tagNumber);
        }
    }

    /** Gets the known case with a tag number, or {@code null}. */
    private T known(int tagNumber) {
        return tagNumber > 0 && tagNumber < this.byTagNumber.length
                ? this.byTagNumber[tagNumber]
                : null;
    }

    /** Checks a tag number is from 1 to 65535. */
    private static void checkTagNumber(int tagNumber) {
        if (tagNumber < 1 || tagNumber > MAX_TAG_NUMBER) {
            throw new IllegalArgumentException("not a tag number: " + tagNumber);
        }
    }

    /** Gets the case with the name or the tag number text, or {@code null}. */
    private T ofText(String text) {
        T known = this.byName.get(text);
        if (known != null) {
            return known;
        }
        int tagNumber = Json.parseTag(text);
        return tagNumber == 0 ? null : this.of(tagNumber);
    }

    //
    // Codec
    //

    @Override
    public int size() {
        return 2;
    }

    @Override
    public Absence absence() {
        return Absence.ZERO_TAG;
    }

    @Override
    public void encode(T value, Writer writer) {
        writer.writeShort(value.tagNumber());
    }

    @Override
    public T decode(byte[] bytes, int start, int end, int levels) throws DecodeException {
        Read.checkSize(start, end, 2);
        return this.of(Read.enumTag(bytes, start));
    }

    @Override
    public int compare(T a, T b) {
        return Integer.compare(a.tagNumber(), b.tagNumber());
    }

    @Override
    public boolean equal(T a, T b) {
        return a.tagNumber() == b.tagNumber();
    }

    @Override
    public int hash(T value) {
        return value.tagNumber();
    }

    @Override
    public void writeJson(T value, JsonWriter writer) {
        value.writeJson(writer);
    }

    @Override
    public T readJson(JsonReader reader) throws JsonException {
        if (reader.peek() != JsonReader.Token.STRING) {
            return this.of(Json.readTagNumber(reader));
        }
        String text = reader.nextString();
        T value = this.ofText(text);
        if (value == null) {
            throw reader.error("not a case: " + text);
        }
        return value;
    }

    @Override
    public boolean isTextKey() {
        return true;
    }

    @Override
    public String toKey(T value) {
        return value.caseName();
    }

    @Override
    public T fromKey(String key, JsonReader reader) throws JsonException {
        T value = this.ofText(key);
        if (value == null) {
            throw reader.error("not a case: " + key);
        }
        return value;
    }
}
