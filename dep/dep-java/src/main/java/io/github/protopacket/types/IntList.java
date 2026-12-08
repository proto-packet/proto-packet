package io.github.protopacket.types;

import java.util.AbstractList;
import java.util.Arrays;
import java.util.Collection;
import java.util.RandomAccess;

/**
 * An immutable list of {@code int} values, which are stored without boxing.
 *
 * <p>The {@link #getInt(int)} function gets a value without boxing it.
 */
public final class IntList extends AbstractList<Integer> implements RandomAccess {

    /** The empty list. */
    private static final IntList EMPTY = new IntList(new int[0]);

    /** The values. */
    private final int[] values;

    /**
     * Creates a new list of the {@code values}, which it owns.
     *
     * @param values the values
     */
    private IntList(int[] values) {
        this.values = values;
    }

    /**
     * Gets the empty list.
     *
     * @return the list
     */
    public static IntList of() {
        return EMPTY;
    }

    /**
     * Creates a list of a copy of the {@code values}.
     *
     * @param values the values
     * @return the list
     */
    public static IntList of(int... values) {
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
    public static IntList copyOf(int[] values, int from, int to) {
        return wrap(Arrays.copyOfRange(values, from, to));
    }

    /**
     * Creates a list of the {@code values}.
     *
     * @param values the values, none of which is {@code null}
     * @return the list
     */
    public static IntList copyOf(Collection<Integer> values) {
        if (values instanceof IntList list) {
            return list;
        }
        int[] array = new int[values.size()];
        int index = 0;
        for (Integer value : values) {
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
    public static IntList wrap(int[] values) {
        return values.length == 0 ? EMPTY : new IntList(values);
    }

    @Override
    public int size() {
        return this.values.length;
    }

    @Override
    public Integer get(int index) {
        return this.values[index];
    }

    /**
     * Gets the value at the {@code index}, without boxing it.
     *
     * @param index the index
     * @return the value
     */
    public int getInt(int index) {
        return this.values[index];
    }

    /**
     * Copies the values into a new array.
     *
     * @return the values
     */
    public int[] toIntArray() {
        return this.values.clone();
    }

    @Override
    public boolean equals(Object other) {
        if (other instanceof IntList list) {
            return Arrays.equals(this.values, list.values);
        }
        return super.equals(other);
    }

    @Override
    public int hashCode() {
        int hash = 1;
        for (int value : this.values) {
            hash = 31 * hash + Integer.hashCode(value);
        }
        return hash;
    }
}
