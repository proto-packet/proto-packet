package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.DecodeException.Reason;
import io.github.protopacket.types.Int128;
import io.github.protopacket.types.TimeOfDay;

import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.UUID;

/** The functions that read and check the parts of encoded values. */
public final class Read {

    /** The little-endian view of 2 bytes. */
    private static final VarHandle SHORT =
            MethodHandles.byteArrayViewVarHandle(short[].class, ByteOrder.LITTLE_ENDIAN);

    /** The little-endian view of 4 bytes. */
    private static final VarHandle INT =
            MethodHandles.byteArrayViewVarHandle(int[].class, ByteOrder.LITTLE_ENDIAN);

    /** The little-endian view of 8 bytes. */
    private static final VarHandle LONG =
            MethodHandles.byteArrayViewVarHandle(long[].class, ByteOrder.LITTLE_ENDIAN);

    /** The big-endian view of 8 bytes. */
    private static final VarHandle BIG_LONG =
            MethodHandles.byteArrayViewVarHandle(long[].class, ByteOrder.BIG_ENDIAN);

    /** The bits of the one {@code float} NaN. */
    private static final int FLOAT_NAN = 0x7FC0_0000;

    /** The bits of the one {@code double} NaN. */
    private static final long DOUBLE_NAN = 0x7FF8_0000_0000_0000L;

    private Read() {}

    //
    // Lengths
    //

    /**
     * Checks the bytes from {@code start} to {@code end} are {@code size} bytes.
     *
     * @param start the start
     * @param end the end
     * @param size the size
     * @throws DecodeException if there are more or fewer bytes
     */
    public static void checkSize(int start, int end, int size) throws DecodeException {
        if (end - start != size) {
            throw new DecodeException(end - start < size ? Reason.TOO_SHORT : Reason.TOO_LONG);
        }
    }

    /**
     * Checks the bytes from {@code start} to {@code end} are at least {@code size} bytes.
     *
     * @param start the start
     * @param end the end
     * @param size the size
     * @throws DecodeException if there are fewer bytes
     */
    public static void checkMinSize(int start, int end, int size) throws DecodeException {
        if (end - start < size) {
            throw new DecodeException(Reason.TOO_SHORT);
        }
    }

    /**
     * Checks a value has a level left for itself.
     *
     * @param levels the levels left
     * @throws DecodeException if there are none
     */
    public static void checkLevels(int levels) throws DecodeException {
        if (levels <= 0) {
            throw new DecodeException(Reason.NESTED_TOO_DEEP);
        }
    }

    /**
     * Reads the end at the {@code index} of an end list, which counts from the start of the list.
     *
     * @param bytes the bytes
     * @param ends the offset of the end list
     * @param index the index of the end
     * @param start the start of the element it ends
     * @param limit the end of the bytes it can end at
     * @return the offset of the end
     * @throws DecodeException if the end is before the start or after the limit
     */
    public static int end(byte[] bytes, int ends, int index, int start, int limit)
            throws DecodeException {
        long end = ends + Integer.toUnsignedLong((int) INT.get(bytes, ends + 4 * index));
        if (end < start || end > limit) {
            throw new DecodeException(Reason.INVALID_END);
        }
        return (int) end;
    }

    /**
     * Packs the start and the end of a part of the bytes into one number.
     *
     * @param start the start
     * @param end the end
     * @return the range
     */
    public static long range(int start, int end) {
        return (long) start << 32 | end;
    }

    /**
     * Gets the start of a range.
     *
     * @param range the range
     * @return the start
     */
    public static int rangeStart(long range) {
        return (int) (range >>> 32);
    }

    /**
     * Gets the end of a range.
     *
     * @param range the range
     * @return the end
     */
    public static int rangeEnd(long range) {
        return (int) range;
    }

    //
    // Integers
    //

    /**
     * Reads a byte.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the byte
     */
    public static byte u8(byte[] bytes, int offset) {
        return bytes[offset];
    }

    /**
     * Reads 2 little-endian bytes.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the value
     */
    public static short u16(byte[] bytes, int offset) {
        return (short) SHORT.get(bytes, offset);
    }

    /**
     * Reads 4 little-endian bytes.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the value
     */
    public static int u32(byte[] bytes, int offset) {
        return (int) INT.get(bytes, offset);
    }

    /**
     * Reads 8 little-endian bytes.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the value
     */
    public static long u64(byte[] bytes, int offset) {
        return (long) LONG.get(bytes, offset);
    }

    /**
     * Reads 16 little-endian bytes.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the value
     */
    public static Int128 u128(byte[] bytes, int offset) {
        return new Int128((long) LONG.get(bytes, offset + 8), (long) LONG.get(bytes, offset));
    }

    //
    // Scalars
    //

    /**
     * Reads a {@code bool} byte.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the value
     * @throws DecodeException if the byte is not 0 or 1
     */
    public static boolean bool(byte[] bytes, int offset) throws DecodeException {
        byte value = bytes[offset];
        if ((value & 0xFE) != 0) {
            throw new DecodeException(Reason.INVALID_BOOL);
        }
        return value != 0;
    }

    /**
     * Reads a bit.
     *
     * @param bytes the bytes
     * @param offset the offset of its byte
     * @param bit the index of the bit, from the low bit
     * @return the bit
     */
    public static boolean bit(byte[] bytes, int offset, int bit) {
        return (bytes[offset] & (1 << bit)) != 0;
    }

    /**
     * Checks the bytes of an absent struct field are 0.
     *
     * @param bytes the bytes
     * @param offset the offset of the field
     * @param size the size of the field
     * @throws DecodeException if a byte is not 0
     */
    public static void checkAbsent(byte[] bytes, int offset, int size) throws DecodeException {
        for (int index = offset; index < offset + size; index++) {
            if (bytes[index] != 0) {
                throw new DecodeException(Reason.INVALID_OPTIONAL);
            }
        }
    }

    /**
     * Checks the bit of an absent {@code bool} struct field is 0.
     *
     * @param bytes the bytes
     * @param offset the offset of its byte
     * @param bit the index of the bit, from the low bit
     * @throws DecodeException if the bit is not 0
     */
    public static void checkAbsentBit(byte[] bytes, int offset, int bit) throws DecodeException {
        if (bit(bytes, offset, bit)) {
            throw new DecodeException(Reason.INVALID_OPTIONAL);
        }
    }

    /**
     * Checks the tail entry of an absent struct field is empty.
     *
     * @param start the start of the entry
     * @param end the end of the entry
     * @throws DecodeException if the entry is not empty
     */
    public static void checkAbsentEntry(int start, int end) throws DecodeException {
        if (start != end) {
            throw new DecodeException(Reason.INVALID_OPTIONAL);
        }
    }

    /**
     * Checks the unused bits of a byte are 0.
     *
     * @param bytes the bytes
     * @param offset the offset of the byte
     * @param used the number of bits used, from the low bit
     * @throws DecodeException if an unused bit is not 0
     */
    public static void checkBitPadding(byte[] bytes, int offset, int used) throws DecodeException {
        if ((bytes[offset] & (0xFF << used) & 0xFF) != 0) {
            throw new DecodeException(Reason.INVALID_BIT_PADDING);
        }
    }

    /**
     * Reads a {@code float}.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the value
     * @throws DecodeException if it is {@code -0.0} or a NaN with other bits than the one NaN
     */
    public static float f32(byte[] bytes, int offset) throws DecodeException {
        int bits = (int) INT.get(bytes, offset);
        if (bits == 0x8000_0000
                || ((bits & 0x7F80_0000) == 0x7F80_0000
                        && (bits & 0x007F_FFFF) != 0
                        && bits != FLOAT_NAN)) {
            throw new DecodeException(Reason.INVALID_FLOAT);
        }
        return Float.intBitsToFloat(bits);
    }

    /**
     * Reads a {@code double}.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the value
     * @throws DecodeException if it is {@code -0.0} or a NaN with other bits than the one NaN
     */
    public static double f64(byte[] bytes, int offset) throws DecodeException {
        long bits = (long) LONG.get(bytes, offset);
        if (bits == 0x8000_0000_0000_0000L
                || ((bits & 0x7FF0_0000_0000_0000L) == 0x7FF0_0000_0000_0000L
                        && (bits & 0x000F_FFFF_FFFF_FFFFL) != 0
                        && bits != DOUBLE_NAN)) {
            throw new DecodeException(Reason.INVALID_FLOAT);
        }
        return Double.longBitsToDouble(bits);
    }

    /**
     * Reads a {@code char}.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the code point
     * @throws DecodeException if it is not a Unicode scalar value
     */
    public static int character(byte[] bytes, int offset) throws DecodeException {
        int value = (int) INT.get(bytes, offset);
        if (Integer.compareUnsigned(value, 0x10FFFF) > 0 || (value >= 0xD800 && value <= 0xDFFF)) {
            throw new DecodeException(Reason.INVALID_CHAR);
        }
        return value;
    }

    /**
     * Reads a {@code uuid}, which is big-endian.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the value
     */
    public static UUID uuid(byte[] bytes, int offset) {
        return new UUID((long) BIG_LONG.get(bytes, offset), (long) BIG_LONG.get(bytes, offset + 8));
    }

    /**
     * Reads a {@code timeofday}.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the nanoseconds since midnight
     * @throws DecodeException if it is not less than a day
     */
    public static long timeOfDay(byte[] bytes, int offset) throws DecodeException {
        long value = (long) LONG.get(bytes, offset);
        if (!TimeOfDay.isValid(value)) {
            throw new DecodeException(Reason.INVALID_TIME_OF_DAY);
        }
        return value;
    }

    /**
     * Reads the tag number of an enum.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the tag number
     * @throws DecodeException if it is 0
     */
    public static int enumTag(byte[] bytes, int offset) throws DecodeException {
        int tag = Short.toUnsignedInt((short) SHORT.get(bytes, offset));
        if (tag == 0) {
            throw new DecodeException(Reason.INVALID_ENUM);
        }
        return tag;
    }

    /**
     * Reads the tag number of a variant, from its first 2 bytes.
     *
     * @param bytes the bytes
     * @param start the start of the variant
     * @param end the end of the variant
     * @return the tag number
     * @throws DecodeException if there are fewer than 2 bytes, or the tag number is 0
     */
    public static int variantTag(byte[] bytes, int start, int end) throws DecodeException {
        checkMinSize(start, end, 2);
        int tag = Short.toUnsignedInt((short) SHORT.get(bytes, start));
        if (tag == 0) {
            throw new DecodeException(Reason.INVALID_VARIANT);
        }
        return tag;
    }

    /**
     * Reads a {@code string}.
     *
     * @param bytes the bytes
     * @param start the start
     * @param end the end
     * @return the string
     * @throws DecodeException if the bytes are not valid UTF-8
     */
    public static String string(byte[] bytes, int start, int end) throws DecodeException {
        checkString(bytes, start, end);
        return new String(bytes, start, end - start, StandardCharsets.UTF_8);
    }

    /**
     * Checks the bytes are a {@code string}, without decoding it.
     *
     * @param bytes the bytes
     * @param start the start
     * @param end the end
     * @throws DecodeException if the bytes are not valid UTF-8
     */
    public static void checkString(byte[] bytes, int start, int end) throws DecodeException {
        int index = start;
        while (index < end && bytes[index] >= 0) {
            index++;
        }
        if (index < end) {
            checkUtf8(bytes, index, end);
        }
    }

    /**
     * Checks the bytes are valid UTF-8.
     *
     * @param bytes the bytes
     * @param start the start
     * @param end the end
     * @throws DecodeException if they are not
     */
    private static void checkUtf8(byte[] bytes, int start, int end) throws DecodeException {
        int index = start;
        while (index < end) {
            int first = bytes[index] & 0xFF;
            if (first < 0x80) {
                index++;
                continue;
            }
            int count;
            int low = 0x80;
            int high = 0xBF;
            if (first >= 0xC2 && first <= 0xDF) {
                count = 1;
            } else if (first >= 0xE0 && first <= 0xEF) {
                count = 2;
                if (first == 0xE0) {
                    low = 0xA0;
                } else if (first == 0xED) {
                    high = 0x9F;
                }
            } else if (first >= 0xF0 && first <= 0xF4) {
                count = 3;
                if (first == 0xF0) {
                    low = 0x90;
                } else if (first == 0xF4) {
                    high = 0x8F;
                }
            } else {
                throw new DecodeException(Reason.INVALID_UTF8);
            }
            if (end - index <= count) {
                throw new DecodeException(Reason.INVALID_UTF8);
            }
            int second = bytes[index + 1] & 0xFF;
            if (second < low || second > high) {
                throw new DecodeException(Reason.INVALID_UTF8);
            }
            for (int next = 2; next <= count; next++) {
                if ((bytes[index + next] & 0xC0) != 0x80) {
                    throw new DecodeException(Reason.INVALID_UTF8);
                }
            }
            index += count + 1;
        }
    }
}
