package io.github.protopacket;

import io.github.protopacket.types.Int128;

import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.UUID;

/**
 * A buffer that values are encoded to, which grows as they are written.
 *
 * <p>A writer can be cleared and used again, so many values are encoded with one buffer.
 *
 * <p>The functions that write parts of a value are for generated code. A value is written whole
 * with its own {@code encodeTo(Writer)}.
 */
public final class Writer {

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

    /** The most bytes an array can hold. */
    private static final int MAX_LENGTH = Integer.MAX_VALUE - 8;

    /** The capacity of a new writer. */
    private static final int DEFAULT_CAPACITY = 64;

    /** The largest capacity of a buffer that a thread keeps. */
    private static final int MAX_KEPT_CAPACITY = 64 * 1024;

    /** The fewest chars of a string that is faster to encode with the JDK. */
    private static final int MIN_JDK_CHARS = 16;

    /**
     * The place where each thread keeps its buffer for the next value it encodes.
     *
     * <p>The place is empty while the thread encodes a value, so a value that is encoded within
     * another has a buffer of its own.
     */
    private static final ThreadLocal<byte[][]> KEPT = ThreadLocal.withInitial(() -> new byte[1][]);

    /** The bytes, of which the first {@code length} are written. */
    private byte[] bytes;

    /** The number of bytes written. */
    private int length;

    /** The levels that are left for the value being written. */
    private int levels;

    /** The place where the thread keeps the buffer, or {@code null} if it doesn't keep it. */
    private byte[][] kept;

    /** Creates a new writer. */
    public Writer() {
        this(DEFAULT_CAPACITY);
    }

    /**
     * Creates a new writer with the {@code capacity}.
     *
     * @param capacity the number of bytes it holds before it grows
     */
    public Writer(int capacity) {
        this(new byte[Math.max(capacity, 0)]);
    }

    /**
     * Creates a new writer with the {@code buffer}.
     *
     * @param buffer the bytes it writes to before it grows
     */
    private Writer(byte[] buffer) {
        this.bytes = buffer;
        this.levels = Packet.MAX_NESTED_LEVELS;
    }

    /**
     * Encodes any form of a value.
     *
     * @param source the form of the value
     * @return the encoded value
     * @throws EncodeException if the value can't be encoded
     */
    public static byte[] encode(Source<?> source) {
        Writer writer = borrow();
        source.encodeTo(writer);
        return writer.finish();
    }

    /**
     * Creates a new writer with the buffer of the thread, which {@link #finish()} gives back.
     *
     * <p>A virtual thread keeps no buffer, since a program can have very many of them.
     *
     * @return the writer
     */
    static Writer borrow() {
        if (Thread.currentThread().isVirtual()) {
            return new Writer();
        }
        byte[][] kept = KEPT.get();
        byte[] buffer = kept[0];
        kept[0] = null;
        Writer writer = buffer == null ? new Writer() : new Writer(buffer);
        writer.kept = kept;
        return writer;
    }

    /**
     * Copies the bytes written into a new array, and gives the buffer back to the thread.
     *
     * <p>The writer can't be used after this.
     *
     * @return the bytes
     */
    byte[] finish() {
        if (this.kept != null && this.bytes.length <= MAX_KEPT_CAPACITY) {
            this.kept[0] = this.bytes;
        }
        return toByteArray();
    }

    /**
     * Gets the number of bytes written.
     *
     * @return the length
     */
    public int length() {
        return this.length;
    }

    /**
     * Copies the bytes written into a new array.
     *
     * @return the bytes
     */
    public byte[] toByteArray() {
        return Arrays.copyOf(this.bytes, this.length);
    }

    /**
     * Copies the bytes written into the {@code target}, from the {@code offset}.
     *
     * @param target the bytes to copy them into
     * @param offset the offset of the first byte
     */
    public void copyTo(byte[] target, int offset) {
        System.arraycopy(this.bytes, 0, target, offset, this.length);
    }

    /** Clears the bytes written, so the writer can be used again. */
    public void clear() {
        this.length = 0;
        this.levels = Packet.MAX_NESTED_LEVELS;
    }

    /**
     * Enters a struct, a message or a variant, which is a level.
     *
     * @throws EncodeException if the value nests more than {@link Packet#MAX_NESTED_LEVELS} levels
     */
    public void enter() {
        if (this.levels == 0) {
            throw new EncodeException(EncodeException.Reason.NESTED_TOO_DEEP);
        }
        this.levels--;
    }

    /** Exits the struct, the message or the variant that was entered last. */
    public void exit() {
        this.levels++;
    }

    /**
     * Writes a byte.
     *
     * @param value the byte, of which the low 8 bits are written
     */
    public void writeByte(int value) {
        ensure(1);
        this.bytes[this.length++] = (byte) value;
    }

    /**
     * Writes the little-endian 2 bytes.
     *
     * @param value the value, of which the low 16 bits are written
     */
    public void writeShort(int value) {
        ensure(2);
        SHORT.set(this.bytes, this.length, (short) value);
        this.length += 2;
    }

    /**
     * Writes the little-endian 4 bytes.
     *
     * @param value the value
     */
    public void writeInt(int value) {
        ensure(4);
        INT.set(this.bytes, this.length, value);
        this.length += 4;
    }

    /**
     * Writes the little-endian 8 bytes.
     *
     * @param value the value
     */
    public void writeLong(long value) {
        ensure(8);
        LONG.set(this.bytes, this.length, value);
        this.length += 8;
    }

    /**
     * Writes the little-endian 16 bytes of a 128-bit integer.
     *
     * @param value the value
     */
    public void writeInt128(Int128 value) {
        ensure(16);
        LONG.set(this.bytes, this.length, value.low());
        LONG.set(this.bytes, this.length + 8, value.high());
        this.length += 16;
    }

    /**
     * Writes the big-endian 16 bytes of a UUID.
     *
     * @param value the value
     */
    public void writeUuid(UUID value) {
        ensure(16);
        BIG_LONG.set(this.bytes, this.length, value.getMostSignificantBits());
        BIG_LONG.set(this.bytes, this.length + 8, value.getLeastSignificantBits());
        this.length += 16;
    }

    /**
     * Writes the 4 bytes of a float, as {@code 0.0} if it is {@code -0.0}, or the one NaN if it is
     * a NaN.
     *
     * @param value the value
     */
    public void writeFloat(float value) {
        writeInt(value == 0.0f ? 0 : Float.floatToIntBits(value));
    }

    /**
     * Writes the 8 bytes of a double, as {@code 0.0} if it is {@code -0.0}, or the one NaN if it
     * is a NaN.
     *
     * @param value the value
     */
    public void writeDouble(double value) {
        writeLong(value == 0.0 ? 0 : Double.doubleToLongBits(value));
    }

    /**
     * Writes the 4 bytes of a char.
     *
     * @param value the code point
     * @throws EncodeException if the {@code value} is not a Unicode scalar value
     */
    public void writeChar(int value) {
        if (value < 0 || value > 0x10FFFF || (value >= 0xD800 && value <= 0xDFFF)) {
            throw new EncodeException(EncodeException.Reason.INVALID_CHAR);
        }
        writeInt(value);
    }

    /**
     * Writes the bytes.
     *
     * @param value the bytes
     */
    public void writeBytes(byte[] value) {
        writeBytes(value, 0, value.length);
    }

    /**
     * Writes the {@code count} bytes from the {@code offset}.
     *
     * @param value the bytes
     * @param offset the offset of the first byte
     * @param count the number of bytes
     */
    public void writeBytes(byte[] value, int offset, int count) {
        ensure(count);
        System.arraycopy(value, offset, this.bytes, this.length, count);
        this.length += count;
    }

    /**
     * Writes the {@code count} zero bytes.
     *
     * @param count the number of bytes
     */
    public void writeZeros(int count) {
        ensure(count);
        Arrays.fill(this.bytes, this.length, this.length + count, (byte) 0);
        this.length += count;
    }

    /**
     * Writes the UTF-8 bytes of a string.
     *
     * <p>The JDK writes a question mark for half of a surrogate pair. A string with a question mark
     * is therefore encoded here, where the half is an error.
     *
     * @param value the string
     * @throws EncodeException if the string has half of a surrogate pair
     */
    public void writeString(String value) {
        int count = value.length();
        if (count >= MIN_JDK_CHARS) {
            byte[] utf8 = value.getBytes(StandardCharsets.UTF_8);
            if (!hasQuestionMark(utf8)) {
                writeBytes(utf8);
                return;
            }
        }
        ensure(count);
        byte[] target = this.bytes;
        int offset = this.length;
        int index = 0;
        while (index < count) {
            char c = value.charAt(index);
            if (c >= 0x80) {
                break;
            }
            target[offset++] = (byte) c;
            index++;
        }
        this.length = offset;
        if (index < count) {
            writeStringTail(value, index);
        }
    }

    /**
     * Checks if the bytes have a question mark.
     *
     * @param bytes the bytes, of which there are 8 or more
     * @return whether they have one
     */
    private static boolean hasQuestionMark(byte[] bytes) {
        int last = bytes.length - 8;
        long marks = questionMarks((long) LONG.get(bytes, last));
        for (int offset = 0; offset < last; offset += 8) {
            marks |= questionMarks((long) LONG.get(bytes, offset));
        }
        return marks != 0;
    }

    /**
     * Finds the question marks in 8 bytes.
     *
     * @param bytes the bytes
     * @return 0 if there are none
     */
    private static long questionMarks(long bytes) {
        long zeros = bytes ^ 0x3F3F3F3F3F3F3F3FL;
        return (zeros - 0x0101010101010101L) & ~zeros & 0x8080808080808080L;
    }

    /**
     * Writes the UTF-8 bytes of the chars of a string from the {@code index}, which isn't ASCII.
     *
     * @param value the string
     * @param index the index of the first char
     */
    private void writeStringTail(String value, int index) {
        int count = value.length();
        ensure(Math.multiplyExact(count - index, 3));
        byte[] target = this.bytes;
        int offset = this.length;
        while (index < count) {
            char c = value.charAt(index++);
            if (c < 0x80) {
                target[offset++] = (byte) c;
            } else if (c < 0x800) {
                target[offset++] = (byte) (0xC0 | (c >> 6));
                target[offset++] = (byte) (0x80 | (c & 0x3F));
            } else if (!Character.isSurrogate(c)) {
                target[offset++] = (byte) (0xE0 | (c >> 12));
                target[offset++] = (byte) (0x80 | ((c >> 6) & 0x3F));
                target[offset++] = (byte) (0x80 | (c & 0x3F));
            } else {
                char low = index < count ? value.charAt(index) : 0;
                if (!Character.isHighSurrogate(c) || !Character.isLowSurrogate(low)) {
                    throw new EncodeException(EncodeException.Reason.INVALID_STRING);
                }
                index++;
                int codePoint = Character.toCodePoint(c, low);
                target[offset++] = (byte) (0xF0 | (codePoint >> 18));
                target[offset++] = (byte) (0x80 | ((codePoint >> 12) & 0x3F));
                target[offset++] = (byte) (0x80 | ((codePoint >> 6) & 0x3F));
                target[offset++] = (byte) (0x80 | (codePoint & 0x3F));
            }
        }
        this.length = offset;
    }

    /**
     * Reserves {@code count} bytes, which hold anything until they are set.
     *
     * @param count the number of bytes
     * @return the offset of the first of them
     */
    public int reserve(int count) {
        ensure(count);
        int offset = this.length;
        this.length += count;
        return offset;
    }

    /**
     * Sets the byte at the {@code offset}, which was written before.
     *
     * @param offset the offset
     * @param value the byte, of which the low 8 bits are set
     */
    public void setByte(int offset, int value) {
        this.bytes[offset] = (byte) value;
    }

    /**
     * Sets the little-endian 2 bytes at the {@code offset}, which were written before.
     *
     * @param offset the offset
     * @param value the value, of which the low 16 bits are set
     */
    public void setShort(int offset, int value) {
        SHORT.set(this.bytes, offset, (short) value);
    }

    /**
     * Sets the little-endian 4 bytes at the {@code offset}, which were written before.
     *
     * @param offset the offset
     * @param value the value
     */
    public void setInt(int offset, int value) {
        INT.set(this.bytes, offset, value);
    }

    /**
     * Sets the end at the {@code index} of the end list at the {@code ends} offset to where the
     * bytes end now.
     *
     * <p>An end counts from the start of its end list.
     *
     * @param ends the offset of the end list
     * @param index the index of the end
     */
    public void setEnd(int ends, int index) {
        INT.set(this.bytes, ends + 4 * index, this.length - ends);
    }

    /**
     * Ensures the bytes can hold {@code count} more.
     *
     * @param count the number of bytes
     */
    private void ensure(int count) {
        if (this.bytes.length - this.length < count) {
            grow(count);
        }
    }

    /**
     * Grows the bytes so they hold {@code count} more.
     *
     * @param count the number of bytes
     * @throws EncodeException if the bytes would be larger than an array can be
     */
    private void grow(int count) {
        long needed = (long) this.length + count;
        if (count < 0 || needed > MAX_LENGTH) {
            throw new EncodeException(EncodeException.Reason.TOO_LARGE);
        }
        long doubled = Math.max(2L * this.bytes.length, DEFAULT_CAPACITY);
        int capacity = (int) Math.min(Math.max(doubled, needed), MAX_LENGTH);
        this.bytes = Arrays.copyOf(this.bytes, capacity);
    }
}
