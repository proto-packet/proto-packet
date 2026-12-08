package io.github.protopacket.types;

import java.util.Objects;

/**
 * A field of a message with a tag number that its type doesn't know, which is kept as its bytes.
 *
 * @param tagNumber the tag number, from 1 to 65535
 * @param value the encoded value
 */
public record UnknownField(int tagNumber, ByteList value) {

    /**
     * Creates a new unknown field.
     *
     * @param tagNumber the tag number, from 1 to 65535
     * @param value the encoded value
     * @throws IllegalArgumentException if the tag number is out of its range
     */
    public UnknownField {
        if (tagNumber < 1 || tagNumber > 0xFFFF) {
            throw new IllegalArgumentException("a tag number out of range: " + tagNumber);
        }
        Objects.requireNonNull(value, "value");
    }
}
