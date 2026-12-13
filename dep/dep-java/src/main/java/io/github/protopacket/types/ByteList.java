package io.github.protopacket.types;

import io.github.protopacket.Writer;
import io.github.protopacket.json.JsonWriter;

import java.nio.ByteBuffer;
import java.util.AbstractList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Objects;
import java.util.RandomAccess;

/**
 * An immutable list of {@code byte} values, which are stored without boxing.
 *
 * <p>The {@link #getByte(int)} function gets a value without boxing it. The list of the bytes of a
 * ref is a view of its bytes.
 */
public final class ByteList extends AbstractList<Byte> implements RandomAccess {

    /** The empty list. */
    private static final ByteList EMPTY = new ByteList(new byte[0], 0, 0);

    /** The array of the values. */
    private final byte[] values;

    /** The index of the first value in the array. */
    private final int from;

    /** The number of values. */
    private final int size;

    /**
     * Creates a new list of the values of the array from the index {@code from} to {@code to}.
     *
     * @param values the array
     * @param from the index of the first value
     * @param to the index after the last value
     */
    private ByteList(byte[] values, int from, int to) {
        this.values = values;
        this.from = from;
        this.size = to - from;
    }

    /**
     * Gets the empty list.
     *
     * @return the list
     */
    public static ByteList of() {
        return EMPTY;
    }

    /**
     * Creates a list of a copy of the {@code values}.
     *
     * @param values the values
     * @return the list
     */
    public static ByteList of(byte... values) {
        return wrap(values.clone());
    }

    /**
     * Creates a list of a copy of the {@code values} from the index {@code from} to {@code to}.
     *
     * @param values the values
     * @param from the index of the first value
     * @param to the index after the last value
     * @return the list
     */
    public static ByteList copyOf(byte[] values, int from, int to) {
        return wrap(Arrays.copyOfRange(values, from, to));
    }

    /**
     * Creates a list of the {@code values}.
     *
     * @param values the values, none of which is {@code null}
     * @return the list
     */
    public static ByteList copyOf(Collection<Byte> values) {
        if (values instanceof ByteList list) {
            return list;
        }
        byte[] array = new byte[values.size()];
        int index = 0;
        for (Byte value : values) {
            array[index++] = value;
        }
        return wrap(array);
    }

    /**
     * Creates a list of the {@code values}, without copying them.
     *
     * <p>The list owns the array, which must not be changed after.
     *
     * @param values the values
     * @return the list
     */
    public static ByteList wrap(byte[] values) {
        return wrap(values, 0, values.length);
    }

    /**
     * Creates a list of the {@code values} from the index {@code from} to {@code to}, without
     * copying them.
     *
     * <p>The list views the array, which must not be changed after.
     *
     * @param values the values
     * @param from the index of the first value
     * @param to the index after the last value
     * @return the list
     * @throws IndexOutOfBoundsException if the indexes are not a range of the array
     */
    public static ByteList wrap(byte[] values, int from, int to) {
        Objects.checkFromToIndex(from, to, values.length);
        return from == to ? EMPTY : new ByteList(values, from, to);
    }

    @Override
    public int size() {
        return this.size;
    }

    @Override
    public Byte get(int index) {
        return getByte(index);
    }

    /**
     * Gets the value at the {@code index}, without boxing it.
     *
     * @param index the index
     * @return the value
     */
    public byte getByte(int index) {
        return this.values[this.from + Objects.checkIndex(index, this.size)];
    }

    /**
     * Copies the values into a new array.
     *
     * @return the values
     */
    public byte[] toByteArray() {
        return Arrays.copyOfRange(this.values, this.from, this.from + this.size);
    }

    /**
     * Gets a read-only buffer of the values, without copying them.
     *
     * @return the buffer, from its first value to its last
     */
    public ByteBuffer asByteBuffer() {
        return ByteBuffer.wrap(this.values, this.from, this.size).slice().asReadOnlyBuffer();
    }

    /**
     * Writes the values to the end of the writer, without copying them.
     *
     * @param writer the writer
     */
    public void writeTo(Writer writer) {
        writer.writeBytes(this.values, this.from, this.size);
    }

    /**
     * Writes the values as base-64 JSON text, without copying them.
     *
     * @param writer the writer
     */
    public void writeBase64(JsonWriter writer) {
        writer.base64(this.values, this.from, this.size);
    }

    /**
     * Compares the values to the values of another list as unsigned bytes, with a list before the
     * ones it starts.
     *
     * @param other the other list
     * @return the order of this list to the {@code other}
     */
    public int compareUnsigned(ByteList other) {
        return Arrays.compareUnsigned(
                this.values,
                this.from,
                this.from + this.size,
                other.values,
                other.from,
                other.from + other.size);
    }

    @Override
    public boolean equals(Object other) {
        if (other instanceof ByteList list) {
            return Arrays.equals(
                    this.values,
                    this.from,
                    this.from + this.size,
                    list.values,
                    list.from,
                    list.from + list.size);
        }
        return super.equals(other);
    }

    @Override
    public int hashCode() {
        int hash = 1;
        for (int index = this.from; index < this.from + this.size; index++) {
            hash = 31 * hash + Byte.hashCode(this.values[index]);
        }
        return hash;
    }
}
