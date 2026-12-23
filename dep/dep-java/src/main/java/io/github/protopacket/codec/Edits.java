package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.EncodeException;
import io.github.protopacket.Writer;
import io.github.protopacket.types.BooleanList;
import io.github.protopacket.types.ByteList;
import io.github.protopacket.types.DoubleList;
import io.github.protopacket.types.FloatList;
import io.github.protopacket.types.IntList;
import io.github.protopacket.types.LongList;
import io.github.protopacket.types.ShortList;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Objects;
import java.util.SortedMap;
import java.util.SortedSet;
import java.util.TreeMap;
import java.util.TreeSet;

/**
 * The functions of the element setters, which change one element of a list, an array, a set or a
 * map.
 *
 * <p>A native type holds immutable values, so its setters copy the value with the element changed.
 * An absent value is {@code null}.
 *
 * <p>A buf encodes the value again with the element changed. Its value is a range of its valid
 * bytes, or -1 if it is absent. The other elements are copied as their bytes. A buf is a level, so
 * a new element is encoded a level below the first.
 *
 * <p>An absent list, set or map has no elements, and an absent array has none to set. A set and the
 * keys of a map stay in order.
 */
public final class Edits {

    private Edits() {}

    //
    // Native Lists and Arrays
    //

    /**
     * Copies the list with the element at the {@code index} set to the {@code value}.
     *
     * @param values the list, or {@code null} if it is absent
     * @param index the index of the element
     * @param value the value
     * @param <T> the type of an element
     * @return the list
     * @throws IndexOutOfBoundsException if the {@code index} is past the last element
     */
    public static <T> List<T> withElement(List<T> values, int index, T value) {
        List<T> copy = new ArrayList<>(checked(values, index));
        copy.set(index, Objects.requireNonNull(value));
        return List.copyOf(copy);
    }

    /**
     * Copies the list with the element at the {@code index} set to the {@code value}.
     *
     * @param values the list, or {@code null} if it is absent
     * @param index the index of the element
     * @param value the value
     * @return the list
     * @throws IndexOutOfBoundsException if the {@code index} is past the last element
     */
    public static BooleanList withElement(BooleanList values, int index, boolean value) {
        boolean[] array = checked(values, index).toBooleanArray();
        array[index] = value;
        return BooleanList.wrap(array);
    }

    /**
     * Copies the list with the element at the {@code index} set to the {@code value}.
     *
     * @param values the list, or {@code null} if it is absent
     * @param index the index of the element
     * @param value the value
     * @return the list
     * @throws IndexOutOfBoundsException if the {@code index} is past the last element
     */
    public static ByteList withElement(ByteList values, int index, byte value) {
        byte[] array = checked(values, index).toByteArray();
        array[index] = value;
        return ByteList.wrap(array);
    }

    /**
     * Copies the list with the element at the {@code index} set to the {@code value}.
     *
     * @param values the list, or {@code null} if it is absent
     * @param index the index of the element
     * @param value the value
     * @return the list
     * @throws IndexOutOfBoundsException if the {@code index} is past the last element
     */
    public static ShortList withElement(ShortList values, int index, short value) {
        short[] array = checked(values, index).toShortArray();
        array[index] = value;
        return ShortList.wrap(array);
    }

    /**
     * Copies the list with the element at the {@code index} set to the {@code value}.
     *
     * @param values the list, or {@code null} if it is absent
     * @param index the index of the element
     * @param value the value
     * @return the list
     * @throws IndexOutOfBoundsException if the {@code index} is past the last element
     */
    public static IntList withElement(IntList values, int index, int value) {
        int[] array = checked(values, index).toIntArray();
        array[index] = value;
        return IntList.wrap(array);
    }

    /**
     * Copies the list with the element at the {@code index} set to the {@code value}.
     *
     * @param values the list, or {@code null} if it is absent
     * @param index the index of the element
     * @param value the value
     * @return the list
     * @throws IndexOutOfBoundsException if the {@code index} is past the last element
     */
    public static LongList withElement(LongList values, int index, long value) {
        long[] array = checked(values, index).toLongArray();
        array[index] = value;
        return LongList.wrap(array);
    }

    /**
     * Copies the list with the element at the {@code index} set to the {@code value}.
     *
     * @param values the list, or {@code null} if it is absent
     * @param index the index of the element
     * @param value the value
     * @return the list
     * @throws IndexOutOfBoundsException if the {@code index} is past the last element
     */
    public static FloatList withElement(FloatList values, int index, float value) {
        float[] array = checked(values, index).toFloatArray();
        array[index] = value;
        return FloatList.wrap(array);
    }

    /**
     * Copies the list with the element at the {@code index} set to the {@code value}.
     *
     * @param values the list, or {@code null} if it is absent
     * @param index the index of the element
     * @param value the value
     * @return the list
     * @throws IndexOutOfBoundsException if the {@code index} is past the last element
     */
    public static DoubleList withElement(DoubleList values, int index, double value) {
        double[] array = checked(values, index).toDoubleArray();
        array[index] = value;
        return DoubleList.wrap(array);
    }

    /**
     * Checks the {@code index} is an element of the list.
     *
     * @param values the list, or {@code null} if it is absent
     * @param index the index
     * @param <L> the type of the list
     * @return the list
     * @throws IndexOutOfBoundsException if the {@code index} is past the last element
     */
    private static <L extends List<?>> L checked(L values, int index) {
        Objects.checkIndex(index, values == null ? 0 : values.size());
        return values;
    }

    //
    // Native Sets and Maps
    //

    /**
     * Copies the set with the {@code value} added.
     *
     * @param values the set, or {@code null} if it is absent
     * @param value the value
     * @param element the codec of an element
     * @param <T> the type of an element
     * @return the set, which is the same set if the value is in it
     */
    public static <T> SortedSet<T> withElement(SortedSet<T> values, T value, Codec<T> element) {
        Objects.requireNonNull(value);
        if (values != null && values.contains(value)) {
            return values;
        }
        SortedSet<T> copy = new TreeSet<>(element::compare);
        if (values != null) {
            copy.addAll(values);
        }
        copy.add(value);
        return Collections.unmodifiableSortedSet(copy);
    }

    /**
     * Copies the set without the {@code value}.
     *
     * @param values the set, or {@code null} if it is absent
     * @param value the value
     * @param <T> the type of an element
     * @return the set, which is the same set if the value isn't in it
     */
    public static <T> SortedSet<T> withoutElement(SortedSet<T> values, T value) {
        if (values == null || !values.contains(Objects.requireNonNull(value))) {
            return values;
        }
        SortedSet<T> copy = new TreeSet<>(values);
        copy.remove(value);
        return Collections.unmodifiableSortedSet(copy);
    }

    /**
     * Copies the map with the {@code key} set to the {@code value}.
     *
     * @param entries the map, or {@code null} if it is absent
     * @param key the key
     * @param value the value
     * @param keyCodec the codec of a key
     * @param <K> the type of a key
     * @param <V> the type of a value
     * @return the map
     */
    public static <K, V> SortedMap<K, V> withEntry(
            SortedMap<K, V> entries, K key, V value, Codec<K> keyCodec) {
        SortedMap<K, V> copy = new TreeMap<>(keyCodec::compare);
        if (entries != null) {
            copy.putAll(entries);
        }
        copy.put(Objects.requireNonNull(key), Objects.requireNonNull(value));
        return Collections.unmodifiableSortedMap(copy);
    }

    /**
     * Copies the map without the entry of the {@code key}.
     *
     * @param entries the map, or {@code null} if it is absent
     * @param key the key
     * @param <K> the type of a key
     * @param <V> the type of a value
     * @return the map, which is the same map if the key isn't in it
     */
    public static <K, V> SortedMap<K, V> withoutEntry(SortedMap<K, V> entries, K key) {
        if (entries == null || !entries.containsKey(Objects.requireNonNull(key))) {
            return entries;
        }
        SortedMap<K, V> copy = new TreeMap<>(entries);
        copy.remove(key);
        return Collections.unmodifiableSortedMap(copy);
    }

    //
    // Arrays in a Header
    //

    /**
     * Checks the {@code index} is an element of an array in the header of a buf.
     *
     * @param isPresent whether the array is present
     * @param index the index
     * @param length the length of the array
     * @throws IndexOutOfBoundsException if the {@code index} is past the last element, or the
     *     array is absent
     */
    public static void checkIndex(boolean isPresent, int index, int length) {
        Objects.checkIndex(index, isPresent ? length : 0);
    }

    /**
     * Sets an element of an array in the header of a buf to the {@code value}, in place.
     *
     * @param bytes the bytes of the buf
     * @param offset the offset of the element
     * @param element the codec of an element, which is fixed-size
     * @param value the value
     * @param <T> the type of an element
     * @throws EncodeException if the value can't be encoded
     */
    public static <T> void putElement(byte[] bytes, int offset, Codec<T> element, T value) {
        byte[] encoded = encode(element, value);
        System.arraycopy(encoded, 0, bytes, offset, encoded.length);
    }

    //
    // Encoded Lists and Arrays
    //

    /**
     * Encodes the list with the element at the {@code index} set to the {@code value}.
     *
     * @param bytes the bytes of the buf
     * @param range the range of the list, or -1 if it is absent
     * @param element the codec of an element
     * @param index the index of the element
     * @param value the value
     * @param <T> the type of an element
     * @return the encoded list
     * @throws IndexOutOfBoundsException if the {@code index} is past the last element
     * @throws EncodeException if the value can't be encoded
     */
    public static <T> Writer listWithElement(
            byte[] bytes, long range, Codec<T> element, int index, T value) {
        List<byte[]> elements = listElements(bytes, start(range), end(range), element);
        Objects.checkIndex(index, elements.size());
        elements.set(index, encode(element, value));
        return writeList(elements, element);
    }

    /**
     * Encodes the array with the element at the {@code index} set to the {@code value}.
     *
     * @param bytes the bytes of the buf
     * @param range the range of the array, or -1 if it is absent
     * @param element the codec of an element
     * @param length the length of the array
     * @param index the index of the element
     * @param value the value
     * @param <T> the type of an element
     * @return the encoded array
     * @throws IndexOutOfBoundsException if the {@code index} is past the last element, or the
     *     array is absent
     * @throws EncodeException if the value can't be encoded
     */
    public static <T> Writer arrayWithElement(
            byte[] bytes, long range, Codec<T> element, int length, int index, T value) {
        if (range < 0) {
            throw new IndexOutOfBoundsException("the array is absent");
        }
        Objects.checkIndex(index, length);
        List<byte[]> elements = arrayElements(bytes, start(range), end(range), element, length);
        elements.set(index, encode(element, value));
        return writeArray(elements, element);
    }

    //
    // Encoded Sets
    //

    /**
     * Encodes the set with the {@code value} added.
     *
     * @param bytes the bytes of the buf
     * @param range the range of the set, or -1 if it is absent
     * @param element the codec of an element
     * @param value the value
     * @param <T> the type of an element
     * @return the encoded set, or {@code null} if the value is in the set
     * @throws EncodeException if the value can't be encoded
     */
    public static <T> Writer setWithElement(byte[] bytes, long range, Codec<T> element, T value) {
        byte[] encoded = encode(element, value);
        Keys<T> keys = keys(bytes, start(range), end(range), element);
        int found = keys.find(value);
        if (found >= 0) {
            return null;
        }
        keys.encoded.add(-found - 1, encoded);
        return writeList(keys.encoded, element);
    }

    /**
     * Encodes the set without the {@code value}.
     *
     * @param bytes the bytes of the buf
     * @param range the range of the set, or -1 if it is absent
     * @param element the codec of an element
     * @param value the value
     * @param <T> the type of an element
     * @return the encoded set, or {@code null} if the value isn't in the set
     */
    public static <T> Writer setWithoutElement(
            byte[] bytes, long range, Codec<T> element, T value) {
        Keys<T> keys = keys(bytes, start(range), end(range), element);
        int found = keys.find(Objects.requireNonNull(value));
        if (found < 0) {
            return null;
        }
        keys.encoded.remove(found);
        return writeList(keys.encoded, element);
    }

    //
    // Encoded Maps
    //

    /**
     * Encodes the map with the {@code key} set to the {@code value}.
     *
     * @param bytes the bytes of the buf
     * @param range the range of the map, or -1 if it is absent
     * @param keyCodec the codec of a key
     * @param valueCodec the codec of a value
     * @param key the key
     * @param value the value
     * @param <K> the type of a key
     * @param <V> the type of a value
     * @return the encoded map
     * @throws EncodeException if the key or the value can't be encoded
     */
    public static <K, V> Writer mapWithEntry(
            byte[] bytes, long range, Codec<K> keyCodec, Codec<V> valueCodec, K key, V value) {
        byte[] encodedKey = encode(keyCodec, key);
        byte[] encodedValue = encode(valueCodec, value);
        Entries<K> entries = entries(bytes, range, keyCodec, valueCodec);
        int found = entries.keys.find(key);
        if (found >= 0) {
            entries.values.set(found, encodedValue);
        } else {
            entries.keys.encoded.add(-found - 1, encodedKey);
            entries.values.add(-found - 1, encodedValue);
        }
        return entries.write(valueCodec);
    }

    /**
     * Encodes the map without the entry of the {@code key}.
     *
     * @param bytes the bytes of the buf
     * @param range the range of the map, or -1 if it is absent
     * @param keyCodec the codec of a key
     * @param valueCodec the codec of a value
     * @param key the key
     * @param <K> the type of a key
     * @return the encoded map, or {@code null} if the key isn't in the map
     */
    public static <K> Writer mapWithoutEntry(
            byte[] bytes, long range, Codec<K> keyCodec, Codec<?> valueCodec, K key) {
        Entries<K> entries = entries(bytes, range, keyCodec, valueCodec);
        int found = entries.keys.find(Objects.requireNonNull(key));
        if (found < 0) {
            return null;
        }
        entries.keys.encoded.remove(found);
        entries.values.remove(found);
        return entries.write(valueCodec);
    }

    /**
     * The entries of a map, as its keys and the bytes of its values.
     *
     * @param keys the keys
     * @param values the encoded values
     * @param <K> the type of a key
     */
    private record Entries<K>(Keys<K> keys, List<byte[]> values) {

        /**
         * Encodes the entries as a map.
         *
         * @param valueCodec the codec of a value
         * @return the encoded map
         */
        Writer write(Codec<?> valueCodec) {
            Writer writer = new Writer();
            if (this.values.isEmpty()) {
                return writer;
            }
            int start = writer.reserve(4);
            writeList(this.keys.encoded, this.keys.codec, writer);
            writer.setInt(start, writer.length() - start);
            writeArray(this.values, valueCodec, writer);
            return writer;
        }
    }

    /**
     * Gets the entries of the map in the bytes.
     *
     * @param bytes the bytes of the buf
     * @param range the range of the map, or -1 if it is absent
     * @param keyCodec the codec of a key
     * @param valueCodec the codec of a value
     * @param <K> the type of a key
     * @return the entries
     */
    private static <K> Entries<K> entries(
            byte[] bytes, long range, Codec<K> keyCodec, Codec<?> valueCodec) {
        int start = start(range);
        int end = end(range);
        if (start == end) {
            return new Entries<>(keys(bytes, start, end, keyCodec), new ArrayList<>());
        }
        int values = start + Read.u32(bytes, start);
        Keys<K> keys = keys(bytes, start + 4, values, keyCodec);
        int count = keys.encoded.size();
        return new Entries<>(keys, arrayElements(bytes, values, end, valueCodec, count));
    }

    //
    // Keys
    //

    /**
     * The elements of a set or the keys of a map, as their bytes and their values, in order.
     *
     * @param encoded the encoded elements
     * @param values the values
     * @param codec the codec of an element
     * @param <T> the type of an element
     */
    private record Keys<T>(List<byte[]> encoded, List<T> values, Codec<T> codec) {

        /**
         * Finds the {@code value} by its order.
         *
         * @param value the value
         * @return its index, or {@code -1 - index} of where it would be
         */
        int find(T value) {
            return Collections.binarySearch(this.values, value, this.codec::compare);
        }
    }

    /**
     * Gets the elements of the list of keys in the bytes.
     *
     * @param bytes the bytes
     * @param start the start of the list
     * @param end the end of the list
     * @param codec the codec of an element
     * @param <T> the type of an element
     * @return the keys
     */
    private static <T> Keys<T> keys(byte[] bytes, int start, int end, Codec<T> codec) {
        List<byte[]> encoded = listElements(bytes, start, end, codec);
        List<T> values = new ArrayList<>(encoded.size());
        for (byte[] element : encoded) {
            values.add(
                    codec.isBit()
                            ? codec.ofBit(element[0] != 0)
                            : Views.decode(codec, element, 0, element.length));
        }
        return new Keys<>(encoded, values, codec);
    }

    //
    // Elements
    //

    /**
     * Gets the encoded elements of a list, with a bit as one byte of 0 or 1.
     *
     * @param bytes the bytes
     * @param start the start of the list
     * @param end the end of the list
     * @param element the codec of an element
     * @return the elements
     */
    private static List<byte[]> listElements(byte[] bytes, int start, int end, Codec<?> element) {
        if (start == end) {
            return new ArrayList<>();
        }
        if (element.isBit()) {
            return bits(bytes, start, bitCount(bytes, start, end));
        }
        int size = element.size();
        if (size > 0) {
            return fixedElements(bytes, start, (end - start) / size, size);
        }
        return elementsWithEnds(bytes, start + 4, end, Read.u32(bytes, start));
    }

    /**
     * Gets the encoded elements of an array, with a bit as one byte of 0 or 1.
     *
     * @param bytes the bytes
     * @param start the start of the array
     * @param end the end of the array
     * @param element the codec of an element
     * @param count the number of elements
     * @return the elements
     */
    private static List<byte[]> arrayElements(
            byte[] bytes, int start, int end, Codec<?> element, int count) {
        if (element.isBit()) {
            return bits(bytes, start, count);
        }
        int size = element.size();
        if (size >= 0) {
            return fixedElements(bytes, start, count, size);
        }
        return elementsWithEnds(bytes, start, end, count);
    }

    /**
     * Gets the {@code count} bits from the {@code start}, each as a byte of 0 or 1.
     *
     * @param bytes the bytes
     * @param start the start of the bits
     * @param count the number of bits
     * @return the bits
     */
    private static List<byte[]> bits(byte[] bytes, int start, int count) {
        List<byte[]> bits = new ArrayList<>(count + 1);
        for (int index = 0; index < count; index++) {
            int bit = (bytes[start + (index >>> 3)] >>> (index & 7)) & 1;
            bits.add(new byte[] {(byte) bit});
        }
        return bits;
    }

    /**
     * Gets the {@code count} elements of the {@code size} that are back to back.
     *
     * @param bytes the bytes
     * @param start the start of the first element
     * @param count the number of elements
     * @param size the size of an element
     * @return the elements
     */
    private static List<byte[]> fixedElements(byte[] bytes, int start, int count, int size) {
        List<byte[]> elements = new ArrayList<>(count + 1);
        for (int index = 0; index < count; index++) {
            int offset = start + index * size;
            elements.add(Arrays.copyOfRange(bytes, offset, offset + size));
        }
        return elements;
    }

    /**
     * Gets the {@code count} elements after the ends of each element but the last.
     *
     * @param bytes the bytes
     * @param ends the offset of the end list
     * @param end the end of the elements
     * @param count the number of elements, at least 1
     * @return the elements
     */
    private static List<byte[]> elementsWithEnds(byte[] bytes, int ends, int end, int count) {
        List<byte[]> elements = new ArrayList<>(count + 1);
        int start = ends + 4 * (count - 1);
        for (int index = 0; index < count; index++) {
            int next = index + 1 < count ? ends + Read.u32(bytes, ends + 4 * index) : end;
            elements.add(Arrays.copyOfRange(bytes, start, next));
            start = next;
        }
        return elements;
    }

    /**
     * Encodes the elements as a list.
     *
     * @param elements the encoded elements
     * @param element the codec of an element
     * @return the encoded list
     */
    private static Writer writeList(List<byte[]> elements, Codec<?> element) {
        Writer writer = new Writer();
        writeList(elements, element, writer);
        return writer;
    }

    /**
     * Writes the elements as a list.
     *
     * @param elements the encoded elements
     * @param element the codec of an element
     * @param writer the writer
     */
    private static void writeList(List<byte[]> elements, Codec<?> element, Writer writer) {
        int count = elements.size();
        if (count == 0) {
            return;
        }
        if (element.isBit()) {
            byte[] bits = packBits(elements, (count >>> 3) + 1);
            bits[count >>> 3] |= (byte) (1 << (count & 7));
            writer.writeBytes(bits);
        } else if (element.size() > 0) {
            elements.forEach(writer::writeBytes);
        } else {
            writer.writeInt(count);
            writeWithEnds(elements, writer);
        }
    }

    /**
     * Encodes the elements as an array.
     *
     * @param elements the encoded elements
     * @param element the codec of an element
     * @return the encoded array
     */
    private static Writer writeArray(List<byte[]> elements, Codec<?> element) {
        Writer writer = new Writer();
        writeArray(elements, element, writer);
        return writer;
    }

    /**
     * Writes the elements as an array.
     *
     * @param elements the encoded elements
     * @param element the codec of an element
     * @param writer the writer
     */
    private static void writeArray(List<byte[]> elements, Codec<?> element, Writer writer) {
        if (element.isBit()) {
            writer.writeBytes(packBits(elements, (elements.size() + 7) >>> 3));
        } else if (element.size() >= 0) {
            elements.forEach(writer::writeBytes);
        } else if (!elements.isEmpty()) {
            writeWithEnds(elements, writer);
        }
    }

    /**
     * Packs the bits 8 to a byte from the low bit.
     *
     * @param bits the bits, each a byte of 0 or 1
     * @param size the number of bytes
     * @return the bytes
     */
    private static byte[] packBits(List<byte[]> bits, int size) {
        byte[] bytes = new byte[size];
        for (int index = 0; index < bits.size(); index++) {
            bytes[index >>> 3] |= (byte) (bits.get(index)[0] << (index & 7));
        }
        return bytes;
    }

    /**
     * Writes the ends of each element but the last, then the elements.
     *
     * @param elements the encoded elements, at least 1
     * @param writer the writer
     */
    private static void writeWithEnds(List<byte[]> elements, Writer writer) {
        int ends = writer.reserve(4 * (elements.size() - 1));
        for (int index = 0; index < elements.size(); index++) {
            if (index > 0) {
                writer.setEnd(ends, index - 1);
            }
            writer.writeBytes(elements.get(index));
        }
    }

    //
    // Support
    //

    /**
     * Encodes a new element a level below the first, or a bit as one byte of 0 or 1.
     *
     * @param element the codec of an element
     * @param value the value
     * @param <T> the type of an element
     * @return the encoded element
     * @throws EncodeException if the value can't be encoded
     */
    private static <T> byte[] encode(Codec<T> element, T value) {
        Objects.requireNonNull(value);
        if (element.isBit()) {
            return new byte[] {(byte) (element.toBit(value) ? 1 : 0)};
        }
        Writer writer = new Writer();
        writer.enter();
        element.encode(value, writer);
        return writer.toByteArray();
    }

    /**
     * Gets the number of bits of a valid list of bits.
     *
     * @param bytes the bytes
     * @param start the start of the list
     * @param end the end of the list
     * @return the number of bits
     */
    private static int bitCount(byte[] bytes, int start, int end) {
        try {
            return Bits.checkList(bytes, start, end);
        } catch (DecodeException error) {
            throw Views.invalid(error);
        }
    }

    /**
     * Gets the start of a range, or 0 if the field is absent.
     *
     * @param range the range, or -1
     * @return the start
     */
    private static int start(long range) {
        return range < 0 ? 0 : Read.rangeStart(range);
    }

    /**
     * Gets the end of a range, or 0 if the field is absent.
     *
     * @param range the range, or -1
     * @return the end
     */
    private static int end(long range) {
        return range < 0 ? 0 : Read.rangeEnd(range);
    }
}
