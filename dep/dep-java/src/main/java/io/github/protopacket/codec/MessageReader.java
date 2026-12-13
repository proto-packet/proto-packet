package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.DecodeException.Reason;

/**
 * A reader of the fields of an encoded message, in the order of their tag numbers.
 *
 * <p>A message with fields stores the count of its tag numbers above 64, the bits of its tag
 * numbers from 1 to 64, its tag numbers above 64, the ends of each field but the last, then the
 * fields. A message without fields has no bytes.
 */
public final class MessageReader {

    /** The size of the count of tag numbers above 64, and of the bits. */
    private static final int BITS_END = 10;

    /** The bytes. */
    private final byte[] bytes;

    /** The end of the message. */
    private final int end;

    /** The bits of the tag numbers from 1 to 64 that are left. */
    private long bits;

    /** The offset of the next tag number above 64. */
    private int high;

    /** The offset of the end list. */
    private final int ends;

    /** The number of fields. */
    private final int count;

    /** The index of the field. */
    private int index;

    /** The tag number of the field. */
    private int tagNumber;

    /** The start of the field. */
    private int fieldStart;

    /** The end of the field. */
    private int fieldEnd;

    /**
     * Creates a new reader of the fields of the message, and checks its header.
     *
     * @param bytes the bytes
     * @param start the start of the message
     * @param end the end of the message
     * @throws DecodeException if the header is not valid
     */
    public MessageReader(byte[] bytes, int start, int end) throws DecodeException {
        this.bytes = bytes;
        this.end = end;
        this.index = -1;
        if (start == end) {
            this.ends = end;
            this.count = 0;
            this.fieldEnd = end;
            return;
        }
        Read.checkMinSize(start, end, BITS_END);
        int highCount = Short.toUnsignedInt(Read.u16(bytes, start));
        if (highCount > 0xFFFF - 64) {
            throw new DecodeException(Reason.INVALID_MESSAGE);
        }
        this.bits = Read.u64(bytes, start + 2);
        this.high = start + BITS_END;
        this.ends = this.high + 2 * highCount;
        this.count = Long.bitCount(this.bits) + highCount;
        if (this.count == 0) {
            throw new DecodeException(Reason.INVALID_MESSAGE);
        }
        Read.checkMinSize(start, end, this.ends - start + 4 * (this.count - 1));
        int last = 64;
        for (int offset = this.high; offset < this.ends; offset += 2) {
            int tag = Short.toUnsignedInt(Read.u16(bytes, offset));
            if (tag <= last) {
                throw new DecodeException(Reason.INVALID_MESSAGE);
            }
            last = tag;
        }
        this.fieldEnd = this.ends + 4 * (this.count - 1);
    }

    /**
     * Moves to the next field.
     *
     * @return whether there is a next field
     * @throws DecodeException if the end of the field is not valid
     */
    public boolean next() throws DecodeException {
        if (++this.index >= this.count) {
            return false;
        }
        if (this.bits != 0) {
            this.tagNumber = Long.numberOfTrailingZeros(this.bits) + 1;
            this.bits &= this.bits - 1;
        } else {
            this.tagNumber = Short.toUnsignedInt(Read.u16(this.bytes, this.high));
            this.high += 2;
        }
        this.fieldStart = this.fieldEnd;
        this.fieldEnd =
                this.index + 1 < this.count
                        ? Read.end(this.bytes, this.ends, this.index, this.fieldStart, this.end)
                        : this.end;
        return true;
    }

    /**
     * Gets the tag number of the field.
     *
     * @return the tag number
     */
    public int tagNumber() {
        return this.tagNumber;
    }

    /**
     * Gets the start of the field.
     *
     * @return the start
     */
    public int start() {
        return this.fieldStart;
    }

    /**
     * Gets the end of the field.
     *
     * @return the end
     */
    public int end() {
        return this.fieldEnd;
    }
}
