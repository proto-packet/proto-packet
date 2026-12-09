package io.github.protopacket.codec;

import io.github.protopacket.EncodeException;
import io.github.protopacket.Writer;

import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.nio.ByteOrder;
import java.util.Arrays;

/**
 * The functions that read the tail of an encoded struct, and that set its fields.
 *
 * <p>The tail of a struct has the ends of each entry but the last, then the entries. An end counts
 * from the start of the end list.
 */
public final class Structs {

    /** The little-endian view of 2 bytes. */
    private static final VarHandle SHORT =
            MethodHandles.byteArrayViewVarHandle(short[].class, ByteOrder.LITTLE_ENDIAN);

    /** The little-endian view of 4 bytes. */
    private static final VarHandle INT =
            MethodHandles.byteArrayViewVarHandle(int[].class, ByteOrder.LITTLE_ENDIAN);

    /** The little-endian view of 8 bytes. */
    private static final VarHandle LONG =
            MethodHandles.byteArrayViewVarHandle(long[].class, ByteOrder.LITTLE_ENDIAN);

    /** The most bytes an array can hold. */
    private static final int MAX_LENGTH = Integer.MAX_VALUE - 8;

    private Structs() {}

    //
    // Tail
    //

    /**
     * Gets the range of an entry of the tail of a valid encoded struct.
     *
     * @param bytes the bytes
     * @param ends the offset of the end list
     * @param count the number of ends
     * @param index the index of the entry
     * @param end the end of the struct
     * @return the range of the entry
     * @see Read#range(int, int)
     */
    public static long entry(byte[] bytes, int ends, int count, int index, int end) {
        int start = index == 0 ? ends + 4 * count : ends + Read.u32(bytes, ends + 4 * (index - 1));
        int stop = index < count ? ends + Read.u32(bytes, ends + 4 * index) : end;
        return Read.range(start, stop);
    }

    /**
     * Sets an entry of the tail of a valid encoded struct, which is all of the bytes.
     *
     * @param bytes the bytes
     * @param ends the offset of the end list
     * @param count the number of ends
     * @param index the index of the entry
     * @param value the encoded value, or {@code null} for an empty entry
     * @return the bytes, which are a new array if the size of the entry changed
     * @throws EncodeException if the struct would be too large
     */
    public static byte[] setEntry(byte[] bytes, int ends, int count, int index, Writer value) {
        long range = entry(bytes, ends, count, index, bytes.length);
        int start = Read.rangeStart(range);
        int stop = Read.rangeEnd(range);
        int length = value == null ? 0 : value.length();
        int change = length - (stop - start);
        if (change == 0) {
            if (value != null) {
                value.copyTo(bytes, start);
            }
            return bytes;
        }
        if ((long) bytes.length + change > MAX_LENGTH) {
            throw new EncodeException(EncodeException.Reason.TOO_LARGE);
        }
        byte[] result = new byte[bytes.length + change];
        System.arraycopy(bytes, 0, result, 0, start);
        if (value != null) {
            value.copyTo(result, start);
        }
        System.arraycopy(bytes, stop, result, start + length, bytes.length - stop);
        for (int next = index; next < count; next++) {
            int offset = ends + 4 * next;
            INT.set(result, offset, (int) INT.get(result, offset) + change);
        }
        return result;
    }

    //
    // Header
    //

    /**
     * Sets a bit of the header of a struct.
     *
     * @param bytes the bytes
     * @param offset the offset of its byte
     * @param bit the index of the bit, from the low bit
     * @param value the bit
     */
    public static void setBit(byte[] bytes, int offset, int bit, boolean value) {
        if (value) {
            bytes[offset] |= (byte) (1 << bit);
        } else {
            bytes[offset] &= (byte) ~(1 << bit);
        }
    }

    /**
     * Sets the bytes of an absent field of the header of a struct, which are zeros.
     *
     * @param bytes the bytes
     * @param offset the offset of the field
     * @param size the size of the field
     */
    public static void clear(byte[] bytes, int offset, int size) {
        Arrays.fill(bytes, offset, offset + size, (byte) 0);
    }

    /**
     * Sets a field of the header of a struct to its encoded value, which is the size of the field.
     *
     * @param bytes the bytes
     * @param offset the offset of the field
     * @param value the encoded value
     */
    public static void put(byte[] bytes, int offset, Writer value) {
        value.copyTo(bytes, offset);
    }

    /**
     * Sets a byte.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @param value the byte, of which the low 8 bits are set
     */
    public static void putByte(byte[] bytes, int offset, int value) {
        bytes[offset] = (byte) value;
    }

    /**
     * Sets 2 little-endian bytes.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @param value the value, of which the low 16 bits are set
     */
    public static void putShort(byte[] bytes, int offset, int value) {
        SHORT.set(bytes, offset, (short) value);
    }

    /**
     * Sets 4 little-endian bytes.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @param value the value
     */
    public static void putInt(byte[] bytes, int offset, int value) {
        INT.set(bytes, offset, value);
    }

    /**
     * Sets 8 little-endian bytes.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @param value the value
     */
    public static void putLong(byte[] bytes, int offset, long value) {
        LONG.set(bytes, offset, value);
    }

    /**
     * Sets the 4 bytes of a float, as {@code 0.0} if it is {@code -0.0}, or the one NaN if it is a
     * NaN.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @param value the value
     */
    public static void putFloat(byte[] bytes, int offset, float value) {
        INT.set(bytes, offset, value == 0.0f ? 0 : Float.floatToIntBits(value));
    }

    /**
     * Sets the 8 bytes of a double, as {@code 0.0} if it is {@code -0.0}, or the one NaN if it is
     * a NaN.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @param value the value
     */
    public static void putDouble(byte[] bytes, int offset, double value) {
        LONG.set(bytes, offset, value == 0.0 ? 0 : Double.doubleToLongBits(value));
    }

    /**
     * Sets the 4 bytes of a char.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @param value the code point
     * @throws EncodeException if the {@code value} is not a Unicode scalar value
     */
    public static void putChar(byte[] bytes, int offset, int value) {
        if (value < 0 || value > 0x10FFFF || (value >= 0xD800 && value <= 0xDFFF)) {
            throw new EncodeException(EncodeException.Reason.INVALID_CHAR);
        }
        INT.set(bytes, offset, value);
    }
}
