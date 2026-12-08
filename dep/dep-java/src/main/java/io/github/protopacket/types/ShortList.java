package io.github.protopacket.types;

import java.util.AbstractList;
import java.util.Arrays;
import java.util.Collection;
import java.util.RandomAccess;

/**
 * An immutable list of {@code short} values, which are stored without boxing.
 *
 * <p>The {@link #getShort(int)} function gets a value without boxing it.
 */
public final class ShortList extends AbstractList<Short> implements RandomAccess {

    /** The empty list. */
    private static final ShortList EMPTY = new ShortList(new short[0]);

    /** The values. */
    private final short[] values;

    /**
     * Creates a new list of the {@code values}, which it owns.
     *
     * @param values the values
     */
    private ShortList(short[] values) {
        this.values = values;
    }

    /**
     * Gets the empty list.
     *
     * @return the list
     */
    public static ShortList of() {
        return EMPTY;
    }

    /**
     * Creates a list of a copy of the {@code values}.
     *
     * @param values the values
     * @return the list
     */
    public static ShortList of(short... values) {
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
    public static ShortList copyOf(short[] values, int from, int to) {
        return wrap(Arrays.copyOfRange(values, from, to));
    }

    /**
     * Creates a list of the {@code values}.
     *
     * @param values the values, none of which is {@code null}
     * @return the list
     */
    public static ShortList copyOf(Collection<Short> values) {
        if (values instanceof ShortList list) {
            return list;
        }
        short[] array = new short[values.size()];
        int index = 0;
        for (Short value : values) {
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
    public static ShortList wrap(short[] values) {
        return values.length == 0 ? EMPTY : new ShortList(values);
    }

    @Override
    public int size() {
        return this.values.length;
    }

    @Override
    public Short get(int index) {
        return this.values[index];
    }

    /**
     * Gets the value at the {@code index}, without boxing it.
     *
     * @param index the index
     * @return the value
     */
    public short getShort(int index) {
        return this.values[index];
    }

    /**
     * Copies the values into a new array.
     *
     * @return the values
     */
    public short[] toShortArray() {
        return this.values.clone();
    }

    @Override
    public boolean equals(Object other) {
        if (other instanceof ShortList list) {
            return Arrays.equals(this.values, list.values);
        }
        return super.equals(other);
    }

    @Override
    public int hashCode() {
        int hash = 1;
        for (short value : this.values) {
            hash = 31 * hash + Short.hashCode(value);
        }
        return hash;
    }
}
