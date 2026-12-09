package io.github.protopacket;

/**
 * A form of a value of a generated struct, message or variant, which encodes to the bytes of the
 * value: the value itself, its ref, its buf, its mut or its builder.
 *
 * <p>A builder and a buf take any form of a value they hold, so a value that is already encoded is
 * copied as its bytes.
 *
 * @param <T> the generated type
 */
public interface Source<T> {

    /**
     * Encodes the value to the end of the writer.
     *
     * @param writer the writer
     * @throws EncodeException if the value can't be encoded
     */
    void encodeTo(Writer writer);
}
