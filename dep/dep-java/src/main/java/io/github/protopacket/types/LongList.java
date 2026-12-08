package io.github.protopacket.types;

import java.util.AbstractList;
import java.util.Arrays;
import java.util.Collection;
import java.util.RandomAccess;

/**
 * An immutable list of {@code long} values, which are stored without boxing.
 *
 * <p>The {@link #getLong(int)} function gets a value without boxing it.
 */
public final class LongList extends AbstractList<Long> implements RandomAccess {

    /** The empty list. */
    private static final LongList EMPTY = new LongList(new long[0]);

    /** The values. */
    private final long[] values;

    /**
     * Creates a new list of the {@code values}, which it owns.
     *
     * @param values the values
     */
    private LongList(long[] values) {
        this.values = values;
    }

    /**
     * Gets the empty list.
     *
     * @return the list
     */
    public static LongList of() {
        return EMPTY;
    }

    /**
     * Creates a list of a copy of the {@code values}.
     *
     * @param values the values
     * @return the list
     */
    public static LongList of(long... values) {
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
    public static LongList copyOf(long[] values, int from, int to) {
        return wrap(Arrays.copyOfRange(values, from, to));
    }

    /**
     * Creates a list of the {@code values}.
     *
     * @param values the values, none of which is {@code null}
     * @return the list
     */
    public static LongList copyOf(Collection<Long> values) {
        if (values instanceof LongList list) {
            return list;
        }
        long[] array = new long[values.size()];
        int index = 0;
        for (Long value : values) {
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
    public static LongList wrap(long[] values) {
        return values.length == 0 ? EMPTY : new LongList(values);
    }

    @Override
    public int size() {
        return this.values.length;
    }

    @Override
    public Long get(int index) {
        return this.values[index];
    }

    /**
     * Gets the value at the {@code index}, without boxing it.
     *
     * @param index the index
     * @return the value
     */
    public long getLong(int index) {
        return this.values[index];
    }

    /**
     * Copies the values into a new array.
     *
     * @return the values
     */
    public long[] toLongArray() {
        return this.values.clone();
    }

    @Override
    public boolean equals(Object other) {
        if (other instanceof LongList list) {
            return Arrays.equals(this.values, list.values);
        }
        return super.equals(other);
    }

    @Override
    public int hashCode() {
        int hash = 1;
        for (long value : this.values) {
            hash = 31 * hash + Long.hashCode(value);
        }
        return hash;
    }
}
