package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.DecodeException.Reason;
import io.github.protopacket.Writer;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;
import io.github.protopacket.types.Bitset;
import io.github.protopacket.types.BooleanList;

import java.util.Arrays;

/**
 * The functions of bits: of a {@code bitset}, a list of {@code bool} values and an array of them.
 *
 * <p>A bitset and a list store their bits 8 to a byte from the low bit, then a 1 bit, then 0 bits
 * to the end of the byte. Without bits, they have no bytes. An array stores only its bits.
 */
public final class Bits {

    private Bits() {}

    /**
     * Encodes a bitset.
     *
     * @param value the bitset
     * @param writer the writer
     */
    public static void encodeBitset(Bitset value, Writer writer) {
        int length = value.length();
        if (length == 0) {
            return;
        }
        byte[] bytes = Arrays.copyOf(value.toBytes(), (length >>> 3) + 1);
        bytes[length >>> 3] |= (byte) (1 << (length & 7));
        writer.writeBytes(bytes);
    }

    /**
     * Decodes a bitset.
     *
     * @param bytes the bytes
     * @param start the start
     * @param end the end
     * @return the bitset
     * @throws DecodeException if the bytes are not a bitset
     */
    public static Bitset decodeBitset(byte[] bytes, int start, int end) throws DecodeException {
        int length = bitCount(bytes, start, end);
        byte[] bits = Arrays.copyOfRange(bytes, start, start + ((length + 7) >>> 3));
        if ((length & 7) != 0) {
            bits[bits.length - 1] &= (byte) ((1 << (length & 7)) - 1);
        }
        return Bitset.ofBytes(bits, length);
    }

    /**
     * Encodes a list of {@code bool} values.
     *
     * @param value the list
     * @param writer the writer
     */
    public static void encodeList(BooleanList value, Writer writer) {
        int length = value.size();
        if (length == 0) {
            return;
        }
        byte[] bytes = new byte[(length >>> 3) + 1];
        pack(value, bytes);
        bytes[length >>> 3] |= (byte) (1 << (length & 7));
        writer.writeBytes(bytes);
    }

    /**
     * Decodes a list of {@code bool} values.
     *
     * @param bytes the bytes
     * @param start the start
     * @param end the end
     * @return the list
     * @throws DecodeException if the bytes are not a list
     */
    public static BooleanList decodeList(byte[] bytes, int start, int end) throws DecodeException {
        return unpack(bytes, start, bitCount(bytes, start, end));
    }

    /**
     * Checks the bytes are a bitset or a list of {@code bool} values.
     *
     * @param bytes the bytes
     * @param start the start
     * @param end the end
     * @return the number of bits
     * @throws DecodeException if the bytes are not a list
     */
    public static int checkList(byte[] bytes, int start, int end) throws DecodeException {
        return bitCount(bytes, start, end);
    }

    /**
     * Checks the bytes are an array of {@code bool} values.
     *
     * @param bytes the bytes
     * @param start the start
     * @param end the end
     * @param length the length of the array
     * @throws DecodeException if the bytes are not an array of the length
     */
    public static void checkArray(byte[] bytes, int start, int end, int length)
            throws DecodeException {
        Read.checkSize(start, end, (length + 7) >>> 3);
        if ((length & 7) != 0) {
            Read.checkBitPadding(bytes, end - 1, length & 7);
        }
    }

    /**
     * Encodes an array of {@code bool} values.
     *
     * @param value the array
     * @param writer the writer
     */
    public static void encodeArray(BooleanList value, Writer writer) {
        byte[] bytes = new byte[(value.size() + 7) >>> 3];
        pack(value, bytes);
        writer.writeBytes(bytes);
    }

    /**
     * Decodes an array of {@code bool} values.
     *
     * @param bytes the bytes
     * @param start the start
     * @param end the end
     * @param length the length of the array
     * @return the array
     * @throws DecodeException if the bytes are not an array of the length
     */
    public static BooleanList decodeArray(byte[] bytes, int start, int end, int length)
            throws DecodeException {
        checkArray(bytes, start, end, length);
        return unpack(bytes, start, length);
    }

    /**
     * Reads a JSON array of {@code bool} values.
     *
     * @param reader the reader
     * @return the values
     * @throws JsonException if the next value is not an array of {@code bool} values
     */
    public static boolean[] readBools(JsonReader reader) throws JsonException {
        boolean[] values = new boolean[8];
        int count = 0;
        reader.beginArray();
        while (reader.hasNext()) {
            if (count == values.length) {
                values = Arrays.copyOf(values, 2 * count);
            }
            values[count++] = reader.nextBoolean();
        }
        reader.endArray();
        return Arrays.copyOf(values, count);
    }

    /**
     * Gets the number of bits of a bitset or a list, before its 1 bit.
     *
     * @param bytes the bytes
     * @param start the start
     * @param end the end
     * @return the number of bits
     * @throws DecodeException if the last byte is 0, or the only byte is the 1 bit
     */
    private static int bitCount(byte[] bytes, int start, int end) throws DecodeException {
        if (start == end) {
            return 0;
        }
        int last = bytes[end - 1] & 0xFF;
        if (last == 0 || (end - start == 1 && last == 1)) {
            throw new DecodeException(Reason.INVALID_BIT_PADDING);
        }
        if (end - start > Integer.MAX_VALUE / 8) {
            throw new DecodeException(Reason.TOO_LARGE);
        }
        return 8 * (end - start - 1) + 31 - Integer.numberOfLeadingZeros(last);
    }

    /**
     * Packs the values into the bytes, 8 to a byte from the low bit.
     *
     * @param values the values
     * @param bytes the bytes
     */
    private static void pack(BooleanList values, byte[] bytes) {
        for (int index = 0; index < values.size(); index++) {
            if (values.getBoolean(index)) {
                bytes[index >>> 3] |= (byte) (1 << (index & 7));
            }
        }
    }

    /**
     * Unpacks the {@code length} bits from the {@code start} of the bytes.
     *
     * @param bytes the bytes
     * @param start the start
     * @param length the number of bits
     * @return the values
     */
    private static BooleanList unpack(byte[] bytes, int start, int length) {
        boolean[] values = new boolean[length];
        for (int index = 0; index < length; index++) {
            values[index] = (bytes[start + (index >>> 3)] & (1 << (index & 7))) != 0;
        }
        return BooleanList.wrap(values);
    }
}
