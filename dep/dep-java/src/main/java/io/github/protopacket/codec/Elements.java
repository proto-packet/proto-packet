package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.DecodeException.Reason;
import io.github.protopacket.EncodeException;
import io.github.protopacket.Writer;
import io.github.protopacket.types.BooleanList;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;

/**
 * The functions that encode, decode and check the elements of lists and arrays.
 *
 * <p>A list without elements has no bytes. A list of {@code bool} values is stored like a
 * {@code bitset}, and a list of other fixed-size elements back to back. A list of variable-size
 * or zero-size elements is stored as its count, then the ends of each element but the last, then
 * the elements.
 *
 * <p>An array of {@code bool} values stores only its bits, and an array of other fixed-size
 * elements stores them back to back. An array of variable-size elements stores the ends of each
 * element but the last, then the elements.
 */
final class Elements {

    private Elements() {}

    /**
     * Encodes the elements as a list.
     *
     * @param values the elements, in order
     * @param element the codec of an element
     * @param writer the writer
     * @param <T> the type of an element
     */
    static <T> void encodeList(Collection<? extends T> values, Encoder<T> element, Writer writer) {
        int count = values.size();
        if (count == 0) {
            return;
        }
        if (element.isBit()) {
            Bits.encodeList(toBits(values, element), writer);
            return;
        }
        int size = element.size();
        if (size > 0) {
            for (T value : values) {
                element.encode(value, writer);
            }
            return;
        }
        writer.writeInt(count);
        encodeWithEnds(values, element, writer);
    }

    /**
     * Decodes the elements of a list.
     *
     * @param bytes the bytes
     * @param start the start of the list
     * @param end the end of the list
     * @param element the codec of an element
     * @param levels the levels left for each element
     * @param <T> the type of an element
     * @return the elements
     * @throws DecodeException if the bytes are not a list
     */
    static <T> List<T> decodeList(byte[] bytes, int start, int end, Codec<T> element, int levels)
            throws DecodeException {
        if (start == end) {
            return new ArrayList<>(0);
        }
        if (element.isBit()) {
            return fromBits(Bits.decodeList(bytes, start, end), element);
        }
        int size = element.size();
        if (size > 0) {
            if ((end - start) % size != 0) {
                throw new DecodeException(Reason.INVALID_LIST);
            }
            int count = (end - start) / size;
            List<T> values = new ArrayList<>(count);
            for (int offset = start; offset < end; offset += size) {
                values.add(element.decode(bytes, offset, offset + size, levels));
            }
            return values;
        }
        Read.checkMinSize(start, end, 4);
        int count = Read.u32(bytes, start);
        if (count == 0) {
            throw new DecodeException(Reason.INVALID_LIST);
        }
        if (Integer.compareUnsigned(count, (end - start) / 4) > 0) {
            throw new DecodeException(Reason.TOO_SHORT);
        }
        return decodeWithEnds(bytes, start + 4, end, count, element, levels);
    }

    /**
     * Checks the bytes are a list of the elements, which {@link #decodeList} would accept.
     *
     * @param bytes the bytes
     * @param start the start of the list
     * @param end the end of the list
     * @param element the codec of an element
     * @param levels the levels left for each element
     * @param <T> the type of an element
     * @throws DecodeException if the bytes are not a list
     */
    static <T> void validateList(byte[] bytes, int start, int end, Codec<T> element, int levels)
            throws DecodeException {
        if (start == end) {
            return;
        }
        if (element.isBit()) {
            Bits.checkList(bytes, start, end);
            return;
        }
        int size = element.size();
        if (size > 0) {
            if ((end - start) % size != 0) {
                throw new DecodeException(Reason.INVALID_LIST);
            }
            for (int offset = start; offset < end; offset += size) {
                element.validate(bytes, offset, offset + size, levels);
            }
            return;
        }
        Read.checkMinSize(start, end, 4);
        int count = Read.u32(bytes, start);
        if (count == 0) {
            throw new DecodeException(Reason.INVALID_LIST);
        }
        if (Integer.compareUnsigned(count, (end - start) / 4) > 0) {
            throw new DecodeException(Reason.TOO_SHORT);
        }
        validateWithEnds(bytes, start + 4, end, count, element, levels);
    }

    /**
     * Encodes the elements as an array.
     *
     * @param values the elements, in order
     * @param element the codec of an element
     * @param writer the writer
     * @param <T> the type of an element
     */
    static <T> void encodeArray(Collection<? extends T> values, Encoder<T> element, Writer writer) {
        if (element.isBit()) {
            Bits.encodeArray(toBits(values, element), writer);
            return;
        }
        if (element.size() >= 0) {
            for (T value : values) {
                element.encode(value, writer);
            }
            return;
        }
        encodeWithEnds(values, element, writer);
    }

    /**
     * Decodes the elements of an array.
     *
     * @param bytes the bytes
     * @param start the start of the array
     * @param end the end of the array
     * @param count the number of elements
     * @param element the codec of an element
     * @param levels the levels left for each element
     * @param <T> the type of an element
     * @return the elements
     * @throws DecodeException if the bytes are not an array of the count
     */
    static <T> List<T> decodeArray(
            byte[] bytes, int start, int end, int count, Codec<T> element, int levels)
            throws DecodeException {
        if (element.isBit()) {
            return fromBits(Bits.decodeArray(bytes, start, end, count), element);
        }
        int size = element.size();
        if (size >= 0) {
            Read.checkSize(start, end, Math.multiplyExact(count, size));
            List<T> values = new ArrayList<>(count);
            for (int index = 0; index < count; index++) {
                int offset = start + index * size;
                values.add(element.decode(bytes, offset, offset + size, levels));
            }
            return values;
        }
        if (count == 0) {
            Read.checkSize(start, end, 0);
            return new ArrayList<>(0);
        }
        if (count - 1 > (end - start) / 4) {
            throw new DecodeException(Reason.TOO_SHORT);
        }
        return decodeWithEnds(bytes, start, end, count, element, levels);
    }

    /**
     * Checks the bytes are an array of the elements, which {@link #decodeArray} would accept.
     *
     * @param bytes the bytes
     * @param start the start of the array
     * @param end the end of the array
     * @param count the number of elements
     * @param element the codec of an element
     * @param levels the levels left for each element
     * @param <T> the type of an element
     * @throws DecodeException if the bytes are not an array of the count
     */
    static <T> void validateArray(
            byte[] bytes, int start, int end, int count, Codec<T> element, int levels)
            throws DecodeException {
        if (element.isBit()) {
            Bits.checkArray(bytes, start, end, count);
            return;
        }
        int size = element.size();
        if (size >= 0) {
            Read.checkSize(start, end, Math.multiplyExact(count, size));
            for (int index = 0; index < count; index++) {
                int offset = start + index * size;
                element.validate(bytes, offset, offset + size, levels);
            }
            return;
        }
        if (count == 0) {
            Read.checkSize(start, end, 0);
            return;
        }
        if (count - 1 > (end - start) / 4) {
            throw new DecodeException(Reason.TOO_SHORT);
        }
        validateWithEnds(bytes, start, end, count, element, levels);
    }

    /**
     * Encodes the ends of each element but the last, then the elements.
     *
     * @param values the elements, in order
     * @param element the codec of an element
     * @param writer the writer
     * @param <T> the type of an element
     */
    private static <T> void encodeWithEnds(
            Collection<? extends T> values, Encoder<T> element, Writer writer) {
        if (values.isEmpty()) {
            return;
        }
        int ends = writer.reserve(4 * (values.size() - 1));
        int index = 0;
        for (T value : values) {
            if (index > 0) {
                writer.setEnd(ends, index - 1);
            }
            element.encode(value, writer);
            index++;
        }
        if (writer.length() - (long) ends > 0xFFFF_FFFFL) {
            throw new EncodeException(EncodeException.Reason.TOO_LARGE);
        }
    }

    /**
     * Decodes the ends of each element but the last, then the elements.
     *
     * @param bytes the bytes
     * @param ends the start of the end list
     * @param end the end of the elements
     * @param count the number of elements, at least 1
     * @param element the codec of an element
     * @param levels the levels left for each element
     * @param <T> the type of an element
     * @return the elements
     * @throws DecodeException if the ends or the elements are not valid
     */
    private static <T> List<T> decodeWithEnds(
            byte[] bytes, int ends, int end, int count, Codec<T> element, int levels)
            throws DecodeException {
        int first = ends + 4 * (count - 1);
        Read.checkMinSize(ends, end, 4 * (count - 1));
        List<T> values = new ArrayList<>(count);
        int start = first;
        for (int index = 0; index < count; index++) {
            int next = index + 1 < count ? Read.end(bytes, ends, index, start, end) : end;
            values.add(element.decode(bytes, start, next, levels));
            start = next;
        }
        return values;
    }

    /**
     * Checks the ends of each element but the last, then the elements.
     *
     * @param bytes the bytes
     * @param ends the start of the end list
     * @param end the end of the elements
     * @param count the number of elements, at least 1
     * @param element the codec of an element
     * @param levels the levels left for each element
     * @param <T> the type of an element
     * @throws DecodeException if the ends or the elements are not valid
     */
    private static <T> void validateWithEnds(
            byte[] bytes, int ends, int end, int count, Codec<T> element, int levels)
            throws DecodeException {
        int first = ends + 4 * (count - 1);
        Read.checkMinSize(ends, end, 4 * (count - 1));
        int start = first;
        for (int index = 0; index < count; index++) {
            int next = index + 1 < count ? Read.end(bytes, ends, index, start, end) : end;
            element.validate(bytes, start, next, levels);
            start = next;
        }
    }

    /**
     * Gets the bits of the elements.
     *
     * @param values the elements
     * @param element the codec of an element
     * @param <T> the type of an element
     * @return the bits
     */
    private static <T> BooleanList toBits(Collection<? extends T> values, Encoder<T> element) {
        boolean[] bits = new boolean[values.size()];
        int index = 0;
        for (T value : values) {
            bits[index++] = element.toBit(value);
        }
        return BooleanList.wrap(bits);
    }

    /**
     * Gets the elements of the bits.
     *
     * @param bits the bits
     * @param element the codec of an element
     * @param <T> the type of an element
     * @return the elements
     */
    private static <T> List<T> fromBits(BooleanList bits, Codec<T> element) {
        List<T> values = new ArrayList<>(bits.size());
        for (int index = 0; index < bits.size(); index++) {
            values.add(element.ofBit(bits.getBoolean(index)));
        }
        return values;
    }
}
