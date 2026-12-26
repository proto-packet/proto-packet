package io.github.protopacket.types;

import java.util.Arrays;

/**
 * An immutable list of bits, the value of a {@code bitset}.
 *
 * <p>The bits are stored 8 to a byte, from the low bit of each byte.
 */
public final class Bitset implements Comparable<Bitset> {

    /** The maximum number of bits in a bitset that can be encoded and decoded. */
    public static final int MAX_BITS = (Integer.MAX_VALUE / 8) * 8 - 1;

    /** The empty bitset. */
    private static final Bitset EMPTY = new Bitset(new byte[0], 0);

    /** The bits, with each unused bit 0. */
    private final byte[] bytes;

    /** The number of bits. */
    private final int length;

    /**
     * Creates a new bitset of the {@code bytes}, which it owns.
     *
     * @param bytes the bits, with each unused bit 0
     * @param length the number of bits
     */
    private Bitset(byte[] bytes, int length) {
        this.bytes = bytes;
        this.length = length;
    }

    /**
     * Creates a bitset of the {@code bits}.
     *
     * @param bits the bits
     * @return the bitset
     */
    public static Bitset of(boolean... bits) {
        if (bits.length == 0) {
            return EMPTY;
        }
        byte[] bytes = new byte[(bits.length + 7) >>> 3];
        for (int index = 0; index < bits.length; index++) {
            if (bits[index]) {
                bytes[index >>> 3] |= (byte) (1 << (index & 7));
            }
        }
        return new Bitset(bytes, bits.length);
    }

    /**
     * Creates a bitset of the {@code length} bits in a copy of the {@code bytes}.
     *
     * @param bytes the bits, 8 to a byte from the low bit of each byte
     * @param length the number of bits
     * @return the bitset
     * @throws IllegalArgumentException if the bytes don't hold exactly the bits, or an unused bit
     *     is not 0
     */
    public static Bitset ofBytes(byte[] bytes, int length) {
        if (length < 0 || length > MAX_BITS || bytes.length != (length + 7) >>> 3) {
            throw new IllegalArgumentException("the bytes don't hold exactly the bits");
        }
        if ((length & 7) != 0 && (bytes[bytes.length - 1] & (0xFF << (length & 7))) != 0) {
            throw new IllegalArgumentException("an unused bit is not 0");
        }
        return length == 0 ? EMPTY : new Bitset(bytes.clone(), length);
    }

    /**
     * Gets the number of bits.
     *
     * @return the length
     */
    public int length() {
        return this.length;
    }

    /**
     * Checks if there are no bits.
     *
     * @return whether it is empty
     */
    public boolean isEmpty() {
        return this.length == 0;
    }

    /**
     * Gets the bit at the {@code index}.
     *
     * @param index the index
     * @return the bit
     * @throws IndexOutOfBoundsException if the index is not less than the length
     */
    public boolean get(int index) {
        if (index < 0 || index >= this.length) {
            throw new IndexOutOfBoundsException("index out of range: " + index);
        }
        return (this.bytes[index >>> 3] & (1 << (index & 7))) != 0;
    }

    /**
     * Copies the bits into a new array.
     *
     * @return the bits
     */
    public boolean[] toArray() {
        boolean[] bits = new boolean[this.length];
        for (int index = 0; index < this.length; index++) {
            bits[index] = (this.bytes[index >>> 3] & (1 << (index & 7))) != 0;
        }
        return bits;
    }

    /**
     * Copies the bytes of the bits, 8 to a byte from the low bit of each byte.
     *
     * @return the bytes
     */
    public byte[] toBytes() {
        return this.bytes.clone();
    }

    /**
     * Compares the bits in order, with a bitset before the bitsets it starts.
     *
     * @param other the other bitset
     * @return the order of this bitset to the other
     */
    @Override
    public int compareTo(Bitset other) {
        int common = Math.min(this.length, other.length);
        for (int index = 0; index < common; index++) {
            boolean a = (this.bytes[index >>> 3] & (1 << (index & 7))) != 0;
            boolean b = (other.bytes[index >>> 3] & (1 << (index & 7))) != 0;
            if (a != b) {
                return a ? 1 : -1;
            }
        }
        return Integer.compare(this.length, other.length);
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Bitset bitset
                && this.length == bitset.length
                && Arrays.equals(this.bytes, bitset.bytes);
    }

    @Override
    public int hashCode() {
        return 31 * this.length + Arrays.hashCode(this.bytes);
    }

    /**
     * Gets the bits as {@code 0} and {@code 1} digits, in order.
     *
     * @return the text
     */
    @Override
    public String toString() {
        StringBuilder text = new StringBuilder(this.length);
        for (int index = 0; index < this.length; index++) {
            text.append((this.bytes[index >>> 3] & (1 << (index & 7))) != 0 ? '1' : '0');
        }
        return text.toString();
    }
}
