package io.github.protopacket;

/**
 * A form of any message that drops its fields by their tag numbers.
 *
 * <p>The buf of a message implements it, and the message itself does in Java.
 *
 * @param <T> the generated type
 */
public interface MutableMessage<T> extends MessageView<T> {

    /**
     * Drops the field with the tag number, known or not.
     *
     * @param tagNumber the tag number
     * @return whether the message had the field
     */
    boolean dropField(int tagNumber);

    /**
     * Drops the fields the message doesn't know.
     *
     * <p>A message in a field keeps its own unknown fields.
     */
    void dropUnknownFields();
}
