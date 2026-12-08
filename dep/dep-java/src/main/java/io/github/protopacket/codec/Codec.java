package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.Writer;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;
import io.github.protopacket.json.JsonWriter;

/**
 * The encoding, the JSON, the order and the text of the values of a type.
 *
 * <p>The functions are for values of the type, which are never {@code null}. The equality and the
 * hash code agree with the order.
 *
 * @param <T> the type
 */
public interface Codec<T> {

    /** The size of a type whose values are not all the same size. */
    int VARIABLE = -1;

    /** How an absent optional value of a type is encoded. */
    enum Absence {

        /** A presence byte of 0, then zeros or no bytes. A present value has a presence byte of 1. */
        PRESENCE_BYTE,

        /** The tag number 0 of an enum, which no case has. */
        ZERO_TAG,

        /** No bytes, which no variant is. */
        EMPTY
    }

    //
    // Properties
    //

    /**
     * Gets the size of every encoding, or {@link #VARIABLE}.
     *
     * @return the size
     */
    int size();

    /**
     * Gets how an absent optional value of the type is encoded, when it isn't a struct field.
     *
     * @return the absence
     */
    default Absence absence() {
        return Absence.PRESENCE_BYTE;
    }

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
     * Checks if a value is a bit, which lists and arrays store 8 to a byte.
     *
     * @return whether a value is a bit
     */
    default boolean isBit() {
        return false;
    }

    /**
     * Gets the bit of a value, if a value is a bit.
     *
     * @param value the value
     * @return the bit
     * @throws UnsupportedOperationException if a value is not a bit
     */
    default boolean toBit(T value) {
        throw new UnsupportedOperationException();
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
    // Encoding
    //

    /**
     * Encodes the value.
     *
     * @param value the value
     * @param writer the writer
     */
    void encode(T value, Writer writer);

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
