package io.github.protopacket.types;

import java.util.AbstractList;
import java.util.Arrays;
import java.util.Collection;
import java.util.RandomAccess;

/**
 * An immutable list of {@code boolean} values, which are stored without boxing.
 *
 * <p>The {@link #getBoolean(int)} function gets a value without boxing it.
 */
public final class BooleanList extends AbstractList<Boolean> implements RandomAccess {

    /** The empty list. */
    private static final BooleanList EMPTY = new BooleanList(new boolean[0]);

    /** The values. */
    private final boolean[] values;

    /**
     * Creates a new list of the {@code values}, which it owns.
     *
     * @param values the values
     */
    private BooleanList(boolean[] values) {
        this.values = values;
    }

    /**
     * Gets the empty list.
     *
     * @return the list
     */
    public static BooleanList of() {
        return EMPTY;
    }

    /**
     * Creates a list of a copy of the {@code values}.
     *
     * @param values the values
     * @return the list
     */
    public static BooleanList of(boolean... values) {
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
    public static BooleanList copyOf(boolean[] values, int from, int to) {
        return wrap(Arrays.copyOfRange(values, from, to));
    }

    /**
     * Creates a list of the {@code values}.
     *
     * @param values the values, none of which is {@code null}
     * @return the list
     */
    public static BooleanList copyOf(Collection<Boolean> values) {
        if (values instanceof BooleanList list) {
            return list;
        }
        boolean[] array = new boolean[values.size()];
        int index = 0;
        for (Boolean value : values) {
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
    public static BooleanList wrap(boolean[] values) {
        return values.length == 0 ? EMPTY : new BooleanList(values);
    }

    @Override
    public int size() {
        return this.values.length;
    }

    @Override
    public Boolean get(int index) {
        return this.values[index];
    }

    /**
     * Gets the value at the {@code index}, without boxing it.
     *
     * @param index the index
     * @return the value
     */
    public boolean getBoolean(int index) {
        return this.values[index];
    }

    /**
     * Copies the values into a new array.
     *
     * @return the values
     */
    public boolean[] toBooleanArray() {
        return this.values.clone();
    }

    @Override
    public boolean equals(Object other) {
        if (other instanceof BooleanList list) {
            return Arrays.equals(this.values, list.values);
        }
        return super.equals(other);
    }

    @Override
    public int hashCode() {
        int hash = 1;
        for (boolean value : this.values) {
            hash = 31 * hash + Boolean.hashCode(value);
        }
        return hash;
    }
}
