package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.EncodeException;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;
import io.github.protopacket.json.JsonWriter;

/**
 * The encoding, the decoding, the JSON, the order and the text of the values of a type.
 *
 * <p>The functions are for values of the type, which are never {@code null}. The equality and the
 * hash code agree with the order.
 *
 * @param <T> the type
 */
public interface Codec<T> extends Encoder<T> {

    //
    // Properties
    //

    /**
     * Checks if the type is an optional type, which an optional value of it is written as a JSON
     * array of 0 or 1 values.
     *
     * @return whether it is optional
     */
    default boolean isOptional() {
        return false;
    }

    /**
     * Checks if the JSON of a map with keys of the type is an object, with the keys as text.
     *
     * @return whether a key is text
     */
    default boolean isTextKey() {
        return false;
    }

    /**
     * Gets the value of a bit, if a value is a bit.
     *
     * @param bit the bit
     * @return the value
     * @throws UnsupportedOperationException if a value is not a bit
     */
    default T ofBit(boolean bit) {
        throw new UnsupportedOperationException();
    }

    //
    // Decoding
    //

    /**
     * Decodes a value.
     *
     * @param bytes the bytes
     * @param start the start of the value
     * @param end the end of the value
     * @param levels the levels left for the value
     * @return the value
     * @throws DecodeException if the bytes are not an encoding of a value
     */
    T decode(byte[] bytes, int start, int end, int levels) throws DecodeException;

    /**
     * Checks the bytes are an encoding of a value, which {@link #decode} would accept.
     *
     * <p>A ref checks its bytes with this, which decodes the value unless the codec checks it
     * without decoding it.
     *
     * @param bytes the bytes
     * @param start the start of the value
     * @param end the end of the value
     * @param levels the levels left for the value
     * @throws DecodeException if the bytes are not an encoding of a value
     */
    default void validate(byte[] bytes, int start, int end, int levels) throws DecodeException {
        decode(bytes, start, end, levels);
    }

    //
    // Order
    //

    /**
     * Compares two values.
     *
     * @param a the first value
     * @param b the second value
     * @return the order of {@code a} to {@code b}
     */
    int compare(T a, T b);

    /**
     * Checks if two values are equal.
     *
     * @param a the first value
     * @param b the second value
     * @return whether they are equal
     */
    default boolean equal(T a, T b) {
        return a.equals(b);
    }

    /**
     * Gets the hash code of a value.
     *
     * @param value the value
     * @return the hash code
     */
    default int hash(T value) {
        return value.hashCode();
    }

    //
    // Text
    //

    /**
     * Appends the text of a value, for a {@code toString}.
     *
     * @param value the value
     * @param text the text
     */
    default void format(T value, StringBuilder text) {
        text.append(value);
    }

    /**
     * Writes the JSON of a value.
     *
     * @param value the value
     * @param writer the writer
     * @throws EncodeException if a {@code bigint} has too many digits for JSON
     */
    void writeJson(T value, JsonWriter writer);

    /**
     * Reads the JSON of a value.
     *
     * @param reader the reader
     * @return the value
     * @throws JsonException if the JSON is not a value
     */
    T readJson(JsonReader reader) throws JsonException;

    /**
     * Gets the text of a value as the key of a JSON object.
     *
     * @param value the value
     * @return the text
     * @throws UnsupportedOperationException if a key of the type is not text
     * @throws EncodeException if a {@code bigint} has too many digits for JSON
     */
    default String toKey(T value) {
        throw new UnsupportedOperationException();
    }

    /**
     * Reads a value from its text as the key of a JSON object.
     *
     * @param key the text
     * @param reader the reader, for the levels and the errors
     * @return the value
     * @throws JsonException if the text is not a value
     * @throws UnsupportedOperationException if a key of the type is not text
     */
    default T fromKey(String key, JsonReader reader) throws JsonException {
        throw new UnsupportedOperationException();
    }
}
