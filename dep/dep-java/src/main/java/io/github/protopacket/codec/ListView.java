package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;

import java.util.AbstractList;
import java.util.RandomAccess;

/**
 * A view of the checked bytes of a list or an array, which views an element when it is used.
 *
 * @param <T> the type of an element
 * @param <V> the type of the view of an element
 */
final class ListView<T, V> extends AbstractList<V> implements RandomAccess {

    /** The bytes. */
    private final byte[] bytes;

    /** The start of the elements, or of the end list. */
    private final int start;

    /** The end of the elements. */
    private final int end;

    /** The codec of an element. */
    private final Codec<T> codec;

    /** The viewer of an element. */
    private final Viewer<V> element;

    /** The number of elements. */
    private final int size;

    /** The size of every element, 0 for bits, or -1 for elements after an end list. */
    private final int elementSize;

    /**
     * Creates a view of the elements.
     *
     * @param bytes the bytes
     * @param start the start of the elements, or of the end list
     * @param end the end of the elements
     * @param codec the codec of an element
     * @param element the viewer of an element
     * @param size the number of elements
     * @param elementSize the size of every element, 0 for bits, or -1 for an end list
     */
    private ListView(
            byte[] bytes,
            int start,
            int end,
            Codec<T> codec,
            Viewer<V> element,
            int size,
            int elementSize) {
        this.bytes = bytes;
        this.start = start;
        this.end = end;
        this.codec = codec;
        this.element = element;
        this.size = size;
        this.elementSize = elementSize;
    }

    /**
     * Views a list.
     *
     * @param bytes the bytes
     * @param start the start
     * @param end the end
     * @param codec the codec of an element
     * @param element the viewer of an element
     * @param <T> the type of an element
     * @param <V> the type of the view of an element
     * @return the view
     */
    static <T, V> ListView<T, V> list(
            byte[] bytes, int start, int end, Codec<T> codec, Viewer<V> element) {
        if (start == end) {
            return new ListView<>(bytes, start, end, codec, element, 0, 1);
        }
        if (codec.isBit()) {
            try {
                int count = Bits.checkList(bytes, start, end);
                return new ListView<>(bytes, start, end, codec, element, count, 0);
            } catch (DecodeException error) {
                throw Views.invalid(error);
            }
        }
        int size = codec.size();
        if (size > 0) {
            return new ListView<>(bytes, start, end, codec, element, (end - start) / size, size);
        }
        return new ListView<>(bytes, start + 4, end, codec, element, Read.u32(bytes, start), -1);
    }

    /**
     * Views an array.
     *
     * @param bytes the bytes
     * @param start the start
     * @param end the end
     * @param codec the codec of an element
     * @param element the viewer of an element
     * @param length the length
     * @param <T> the type of an element
     * @param <V> the type of the view of an element
     * @return the view
     */
    static <T, V> ListView<T, V> array(
            byte[] bytes, int start, int end, Codec<T> codec, Viewer<V> element, int length) {
        int size = codec.isBit() ? 0 : codec.size() >= 0 ? codec.size() : -1;
        return new ListView<>(bytes, start, end, codec, element, length, size);
    }

    /**
     * Gets the codec of an element.
     *
     * @return the codec
     */
    Codec<T> codec() {
        return this.codec;
    }

    @Override
    public int size() {
        return this.size;
    }

    @Override
    @SuppressWarnings("unchecked")
    public V get(int index) {
        if (index < 0 || index >= this.size) {
            throw new IndexOutOfBoundsException("index out of range: " + index);
        }
        if (this.elementSize == 0 && this.codec.isBit()) {
            return (V) this.codec.ofBit(isSet(index));
        }
        long range = range(index);
        return this.element.view(this.bytes, Read.rangeStart(range), Read.rangeEnd(range));
    }

    /**
     * Decodes the element at the {@code index}.
     *
     * @param index the index
     * @return the element
     */
    T decode(int index) {
        if (this.elementSize == 0 && this.codec.isBit()) {
            return this.codec.ofBit(isSet(index));
        }
        long range = range(index);
        return Views.decode(this.codec, this.bytes, Read.rangeStart(range), Read.rangeEnd(range));
    }

    /**
     * Gets the bit of the element at the {@code index}.
     *
     * @param index the index
     * @return the bit
     */
    private boolean isSet(int index) {
        return Read.bit(this.bytes, this.start + (index >>> 3), index & 7);
    }

    /**
     * Gets the range of the element at the {@code index}, which isn't a bit.
     *
     * @param index the index
     * @return the range
     */
    private long range(int index) {
        if (this.elementSize >= 0) {
            int offset = this.start + index * this.elementSize;
            return Read.range(offset, offset + this.elementSize);
        }
        int ends = this.start;
        int first = ends + 4 * (this.size - 1);
        int start = index == 0 ? first : ends + Read.u32(this.bytes, ends + 4 * (index - 1));
        int end = index + 1 < this.size ? ends + Read.u32(this.bytes, ends + 4 * index) : this.end;
        return Read.range(start, end);
    }
}
