package io.github.protopacket;

import io.github.protopacket.json.JsonWriter;

/**
 * A value of a generated type: an enum, a struct, a message or a variant.
 *
 * <p>Each generated type also has a {@code CODEC}, a static {@code decode} and a static {@code
 * fromJson}.
 */
public interface Packet {

    /**
     * The most levels a value nests, counting itself.
     *
     * <p>A struct, a message and a variant is each a level, and a value in it is a level below it.
     * A list, an array, a set, a map and an optional value isn't a level.
     */
    int MAX_NESTED_LEVELS = 64;

    /**
     * Encodes the value to the end of the writer.
     *
     * @param writer the writer
     * @throws EncodeException if the value can't be encoded
     */
    void encodeTo(Writer writer);

    /**
     * Encodes the value.
     *
     * @return the bytes
     * @throws EncodeException if the value can't be encoded
     */
    default byte[] encode() {
        Writer writer = Writer.borrow();
        encodeTo(writer);
        return writer.finish();
    }

    /**
     * Writes the JSON of the value.
     *
     * @param writer the writer
     * @throws EncodeException if a {@code bigint} has too many digits for JSON
     */
    void writeJson(JsonWriter writer);

    /**
     * Gets the JSON of the value.
     *
     * @return the JSON text
     * @throws EncodeException if a {@code bigint} has too many digits for JSON
     */
    default String toJson() {
        JsonWriter writer = new JsonWriter();
        writeJson(writer);
        return writer.toString();
    }
}
