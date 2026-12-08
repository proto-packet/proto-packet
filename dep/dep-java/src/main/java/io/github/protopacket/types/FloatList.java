package io.github.protopacket.types;

import io.github.protopacket.codec.Floats;

import java.util.AbstractList;
import java.util.Arrays;
import java.util.Collection;
import java.util.RandomAccess;

/**
 * An immutable list of {@code float} values, which are stored without boxing.
 *
 * <p>The {@link #getFloat(int)} function gets a value without boxing it.
 *
 * <p>A {@code -0.0} is stored as {@code 0.0}, and every NaN as the one NaN.
 */
public final class FloatList extends AbstractList<Float> implements RandomAccess {

    /** The empty list. */
    private static final FloatList EMPTY = new FloatList(new float[0]);

    /** The values. */
    private final float[] values;

    /**
     * Creates a new list of the {@code values}, which it owns.
     *
     * @param values the values
     */
    private FloatList(float[] values) {
        this.values = values;
    }

    /**
     * Gets the empty list.
     *
     * @return the list
     */
    public static FloatList of() {
        return EMPTY;
    }

    /**
     * Creates a list of a copy of the {@code values}.
     *
     * @param values the values
     * @return the list
     */
    public static FloatList of(float... values) {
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
    public static FloatList copyOf(float[] values, int from, int to) {
        return wrap(Arrays.copyOfRange(values, from, to));
    }

    /**
     * Creates a list of the {@code values}.
     *
     * @param values the values, none of which is {@code null}
     * @return the list
     */
    public static FloatList copyOf(Collection<Float> values) {
        if (values instanceof FloatList list) {
            return list;
        }
        float[] array = new float[values.size()];
        int index = 0;
        for (Float value : values) {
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
    public static FloatList wrap(float[] values) {
        for (int index = 0; index < values.length; index++) {
            values[index] = Floats.normalize(values[index]);
        }
        return values.length == 0 ? EMPTY : new FloatList(values);
    }

    @Override
    public int size() {
        return this.values.length;
    }

    @Override
    public Float get(int index) {
        return this.values[index];
    }

    /**
     * Gets the value at the {@code index}, without boxing it.
     *
     * @param index the index
     * @return the value
     */
    public float getFloat(int index) {
        return this.values[index];
    }

    /**
     * Copies the values into a new array.
     *
     * @return the values
     */
    public float[] toFloatArray() {
        return this.values.clone();
    }

    @Override
    public boolean equals(Object other) {
        if (other instanceof FloatList list) {
            return Arrays.equals(this.values, list.values);
        }
        return super.equals(other);
    }

    @Override
    public int hashCode() {
        int hash = 1;
        for (float value : this.values) {
            hash = 31 * hash + Float.hashCode(value);
        }
        return hash;
    }
}
