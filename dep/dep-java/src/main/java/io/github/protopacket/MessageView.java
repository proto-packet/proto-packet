package io.github.protopacket;

import io.github.protopacket.types.ByteList;

/**
 * A form of any message that gets its fields by their tag numbers.
 *
 * <p>The message itself, its ref and its buf implement it.
 *
 * @param <T> the generated type
 */
public interface MessageView<T> extends Source<T> {

    /**
     * Gets the value of the field with the tag number.
     *
     * <p>It is the value in the {@code Optional} of the getter in Java, and the value of the
     * property in Kotlin. A field the message doesn't know is the {@link ByteList} of its encoded
     * value.
     *
     * @param tagNumber the tag number
     * @return the value, or {@code null} if the field is absent
     */
    Object getField(int tagNumber);
}
