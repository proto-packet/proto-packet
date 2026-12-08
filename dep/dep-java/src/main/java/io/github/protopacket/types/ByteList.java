package io.github.protopacket.types;

import io.github.protopacket.Writer;
import io.github.protopacket.json.JsonWriter;

import java.util.AbstractList;
import java.util.Arrays;
import java.util.Collection;
import java.util.RandomAccess;

/**
 * An immutable list of {@code byte} values, which are stored without boxing.
 *
 * <p>The {@link #getByte(int)} function gets a value without boxing it.
 */
public final class ByteList extends AbstractList<Byte> implements RandomAccess {

    /** The empty list. */
    private static final ByteList EMPTY = new ByteList(new byte[0]);

    /** The values. */
    private final byte[] values;

    /**
     * Creates a new list of the {@code values}, which it owns.
     *
     * @param values the values
     */
    private ByteList(byte[] values) {
        this.values = values;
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
        return values.length == 0 ? EMPTY : new ByteList(values);
    }

    @Override
    public int size() {
        return this.values.length;
    }

    @Override
    public Byte get(int index) {
        return this.values[index];
    }

    /**
     * Gets the value at the {@code index}, without boxing it.
     *
     * @param index the index
     * @return the value
     */
    public byte getByte(int index) {
        return this.values[index];
    }

    /**
     * Copies the values into a new array.
     *
     * @return the values
     */
    public byte[] toByteArray() {
        return this.values.clone();
    }

    /**
     * Writes the values to the end of the writer, without copying them.
     *
     * @param writer the writer
     */
    public void writeTo(Writer writer) {
        writer.writeBytes(this.values);
    }

    /**
     * Writes the values as base-64 JSON text, without copying them.
     *
     * @param writer the writer
     */
    public void writeBase64(JsonWriter writer) {
        writer.base64(this.values, 0, this.values.length);
    }

    @Override
    public boolean equals(Object other) {
        if (other instanceof ByteList list) {
            return Arrays.equals(this.values, list.values);
        }
        return super.equals(other);
    }

    @Override
    public int hashCode() {
        int hash = 1;
        for (byte value : this.values) {
            hash = 31 * hash + Byte.hashCode(value);
        }
        return hash;
    }
}
