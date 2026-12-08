package io.github.protopacket;

/**
 * A value of a generated enum: a known case, or an unrecognized tag number.
 *
 * <p>An unrecognized tag number is kept, so it is written back as it is.
 */
public interface PacketEnum extends Packet {

    /**
     * Gets the tag number, from 1 to 65535.
     *
     * @return the tag number
     */
    int tagNumber();

    /**
     * Gets the name of the case in the schema, which is its JSON.
     *
     * @return the name, or the tag number as text if the case is unrecognized
     */
    String caseName();

    /**
     * Checks if the case is a case of the enum.
     *
     * @return whether the case is known
     */
    boolean isKnown();

    @Override
    default void encodeTo(Writer writer) {
        writer.writeShort(tagNumber());
    }
}
