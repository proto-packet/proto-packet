package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.EncodeException;
import io.github.protopacket.Writer;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;
import io.github.protopacket.json.JsonWriter;
import io.github.protopacket.types.ByteList;
import io.github.protopacket.types.UnknownField;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Comparator;
import java.util.List;
import java.util.function.IntPredicate;

/**
 * The functions of messages, for their unknown fields and their order.
 *
 * <p>The unknown fields of a message are an immutable list, in the order of their tag numbers.
 */
public final class Messages {

    private Messages() {}

    /** The order of unknown fields, by tag number. */
    private static final Comparator<UnknownField> ORDER =
            Comparator.comparingInt(UnknownField::tagNumber);

    //
    // Unknown Fields
    //

    /**
     * Copies unknown fields to an immutable list, in the order of their tag numbers.
     *
     * @param fields the fields
     * @param known the tag numbers the message knows, in order
     * @return the list
     * @throws IllegalArgumentException if two fields have the same tag number, or a field has a
     *     tag number the message knows
     */
    public static List<UnknownField> copyUnknownFields(
            Collection<UnknownField> fields, int[] known) {
        List<UnknownField> sorted = new ArrayList<>(fields);
        sorted.sort(ORDER);
        for (int index = 0; index < sorted.size(); index++) {
            int tag = sorted.get(index).tagNumber();
            if (index > 0 && sorted.get(index - 1).tagNumber() == tag) {
                throw new IllegalArgumentException("a repeated tag number: " + tag);
            }
            if (Arrays.binarySearch(known, tag) >= 0) {
                throw new IllegalArgumentException("a known tag number: " + tag);
            }
        }
        return List.copyOf(sorted);
    }

    /**
     * Adds an unknown field read from the bytes, after the unknown fields with lower tag numbers.
     *
     * @param fields the unknown fields, or {@code null} if there are none yet
     * @param tagNumber the tag number
     * @param bytes the bytes
     * @param start the start of the value
     * @param end the end of the value
     * @return the unknown fields
     */
    public static List<UnknownField> addUnknownField(
            List<UnknownField> fields, int tagNumber, byte[] bytes, int start, int end) {
        List<UnknownField> list = fields == null ? new ArrayList<>(2) : fields;
        list.add(new UnknownField(tagNumber, ByteList.copyOf(bytes, start, end)));
        return list;
    }

    /**
     * Freezes the unknown fields read from bytes.
     *
     * @param fields the unknown fields, or {@code null} if there are none
     * @return the immutable list
     */
    public static List<UnknownField> freeze(List<UnknownField> fields) {
        return fields == null ? List.of() : List.copyOf(fields);
    }

    /**
     * Gets the encoded value of the unknown field with the tag number.
     *
     * @param fields the unknown fields
     * @param tagNumber the tag number
     * @return the value, or {@code null} if there is no such field
     */
    public static ByteList unknownField(List<UnknownField> fields, int tagNumber) {
        for (UnknownField field : fields) {
            if (field.tagNumber() == tagNumber) {
                return field.value();
            }
        }
        return null;
    }

    /**
     * Copies the unknown fields without the field with the tag number.
     *
     * @param fields the unknown fields
     * @param tagNumber the tag number
     * @return the immutable list
     */
    public static List<UnknownField> dropUnknownField(List<UnknownField> fields, int tagNumber) {
        List<UnknownField> kept = new ArrayList<>(fields);
        kept.removeIf(field -> field.tagNumber() == tagNumber);
        return List.copyOf(kept);
    }

    /**
     * Gets the bits of the tag numbers of the unknown fields, from 1 to 64.
     *
     * @param fields the unknown fields
     * @return the bits, with the bit {@code n - 1} for the tag number {@code n}
     */
    public static long unknownBits(List<UnknownField> fields) {
        long bits = 0;
        for (UnknownField field : fields) {
            if (field.tagNumber() <= 64) {
                bits |= 1L << (field.tagNumber() - 1);
            }
        }
        return bits;
    }

    /**
     * Gets the number of the unknown fields with a tag number above 64.
     *
     * @param fields the unknown fields
     * @return the number
     */
    public static int unknownHighCount(List<UnknownField> fields) {
        int count = 0;
        for (UnknownField field : fields) {
            if (field.tagNumber() > 64) {
                count++;
            }
        }
        return count;
    }

    /**
     * Writes the tag numbers of the unknown fields that are above {@code from} and below
     * {@code to}.
     *
     * @param writer the writer
     * @param fields the unknown fields
     * @param from the tag number below them
     * @param to the tag number above them
     */
    public static void writeUnknownTags(
            Writer writer, List<UnknownField> fields, int from, int to) {
        for (UnknownField field : fields) {
            if (field.tagNumber() > from && field.tagNumber() < to) {
                writer.writeShort(field.tagNumber());
            }
        }
    }

    /**
     * Writes the values of the unknown fields with tag numbers above {@code from} and below
     * {@code to}.
     *
     * @param writer the writer
     * @param fields the unknown fields
     * @param from the tag number below them
     * @param to the tag number above them
     * @param ends the offset of the end list of the message
     * @param index the index of the next field
     * @return the index of the field after them
     */
    public static int writeUnknownFields(
            Writer writer, List<UnknownField> fields, int from, int to, int ends, int index) {
        int next = index;
        for (UnknownField field : fields) {
            if (field.tagNumber() > from && field.tagNumber() < to) {
                next = startField(writer, ends, next);
                field.value().writeTo(writer);
            }
        }
        return next;
    }

    /**
     * Starts the field at the {@code index}, which ends the field before it.
     *
     * @param writer the writer
     * @param ends the offset of the end list of the message
     * @param index the index of the field
     * @return the index of the next field
     */
    public static int startField(Writer writer, int ends, int index) {
        if (index > 0) {
            writer.setEnd(ends, index - 1);
            if (writer.length() - (long) ends > 0xFFFF_FFFFL) {
                throw new EncodeException(EncodeException.Reason.TOO_LARGE);
            }
        }
        return index + 1;
    }

    //
    // Fields
    //

    /**
     * Finds the field with the tag number in an encoded message.
     *
     * <p>A number that no field can have is an absent field. (ex: 0)
     *
     * @param bytes the bytes
     * @param start the start of the message
     * @param end the end of the message
     * @param tagNumber the tag number
     * @return the range of the value, or -1 if the field is absent
     * @see Read#range(int, int)
     */
    public static long find(byte[] bytes, int start, int end, int tagNumber) {
        if (start == end || tagNumber < 1) {
            return -1;
        }
        int highCount = Short.toUnsignedInt(Read.u16(bytes, start));
        long bits = Read.u64(bytes, start + 2);
        int high = start + 10;
        int ends = high + 2 * highCount;
        int count = Long.bitCount(bits) + highCount;
        int index;
        if (tagNumber <= 64) {
            long bit = 1L << (tagNumber - 1);
            if ((bits & bit) == 0) {
                return -1;
            }
            index = Long.bitCount(bits & (bit - 1));
        } else {
            index = -1;
            int low = 0;
            int top = highCount - 1;
            while (low <= top) {
                int middle = (low + top) >>> 1;
                int tag = Short.toUnsignedInt(Read.u16(bytes, high + 2 * middle));
                if (tag < tagNumber) {
                    low = middle + 1;
                } else if (tag > tagNumber) {
                    top = middle - 1;
                } else {
                    index = Long.bitCount(bits) + middle;
                    break;
                }
            }
            if (index < 0) {
                return -1;
            }
        }
        int fieldStart =
                index == 0
                        ? ends + 4 * (count - 1)
                        : ends + Read.u32(bytes, ends + 4 * (index - 1));
        int fieldEnd = index + 1 < count ? ends + Read.u32(bytes, ends + 4 * index) : end;
        return Read.range(fieldStart, fieldEnd);
    }

    /**
     * Gets the encoded value of the field with the tag number in a valid encoded message.
     *
     * @param bytes the bytes
     * @param start the start of the message
     * @param end the end of the message
     * @param tagNumber the tag number
     * @return a view of the value, or {@code null} if the field is absent
     */
    public static ByteList fieldBytes(byte[] bytes, int start, int end, int tagNumber) {
        long range = find(bytes, start, end, tagNumber);
        return range < 0
                ? null
                : ByteList.wrap(bytes, Read.rangeStart(range), Read.rangeEnd(range));
    }

    /**
     * Reads the unknown fields of a valid encoded message.
     *
     * @param bytes the bytes
     * @param start the start of the message
     * @param end the end of the message
     * @param known the tag numbers the message knows, in order
     * @return the immutable fields, in the order of their tag numbers
     */
    public static List<UnknownField> unknownFields(byte[] bytes, int start, int end, int[] known) {
        try {
            MessageReader fields = new MessageReader(bytes, start, end);
            List<UnknownField> unknown = null;
            while (fields.next()) {
                if (Arrays.binarySearch(known, fields.tagNumber()) < 0) {
                    unknown =
                            addUnknownField(
                                    unknown,
                                    fields.tagNumber(),
                                    bytes,
                                    fields.start(),
                                    fields.end());
                }
            }
            return freeze(unknown);
        } catch (DecodeException error) {
            throw new IllegalStateException("the bytes of a ref are not valid", error);
        }
    }

    /**
     * Sets the field with the tag number of a valid encoded message.
     *
     * <p>A present field is set in place if its value has the same size. Else the message is written
     * again around the field, with the bytes of the other fields copied.
     *
     * @param bytes the bytes of the message
     * @param tagNumber the tag number
     * @param value the encoded value, or {@code null} to clear the field
     * @return the bytes of the message, which are the same array if the field was set in place
     * @throws EncodeException if the message would be too large
     */
    public static byte[] setField(byte[] bytes, int tagNumber, Writer value) {
        long found = find(bytes, 0, bytes.length, tagNumber);
        if (found < 0 && value == null) {
            return bytes;
        }
        if (found >= 0
                && value != null
                && value.length() == Read.rangeEnd(found) - Read.rangeStart(found)) {
            value.copyTo(bytes, Read.rangeStart(found));
            return bytes;
        }
        return rewrite(bytes, tag -> tag != tagNumber, tagNumber, value);
    }

    /**
     * Drops the unknown fields of a valid encoded message.
     *
     * <p>The message is written again once, however many fields it drops.
     *
     * @param bytes the bytes of the message
     * @param known the tag numbers the message knows, in order
     * @return the bytes of the message, which are the same array if it has no unknown fields
     */
    public static byte[] dropUnknownFields(byte[] bytes, int[] known) {
        return unknownFields(bytes, 0, bytes.length, known).isEmpty()
                ? bytes
                : rewrite(bytes, tag -> Arrays.binarySearch(known, tag) >= 0, 0, null);
    }

    /**
     * Writes a valid encoded message again, with the fields it keeps and the field it sets.
     *
     * @param bytes the bytes of the message
     * @param isKept whether the message keeps its field with a tag number
     * @param tagNumber the tag number of the field to set, which the message doesn't keep
     * @param value the encoded value, or {@code null} to set no field
     * @return the bytes of the message
     * @throws EncodeException if the message would be too large
     */
    private static byte[] rewrite(byte[] bytes, IntPredicate isKept, int tagNumber, Writer value) {
        int[] tags = new int[0];
        long[] ranges = new long[0];
        try {
            MessageReader fields = new MessageReader(bytes, 0, bytes.length);
            int count = 0;
            while (fields.next()) {
                if (!isKept.test(fields.tagNumber())) {
                    continue;
                }
                if (count == tags.length) {
                    tags = Arrays.copyOf(tags, Math.max(2 * count, 4));
                    ranges = Arrays.copyOf(ranges, tags.length);
                }
                tags[count] = fields.tagNumber();
                ranges[count] = Read.range(fields.start(), fields.end());
                count++;
            }
            tags = Arrays.copyOf(tags, count);
            ranges = Arrays.copyOf(ranges, count);
        } catch (DecodeException error) {
            throw new IllegalStateException("the bytes of a buf are not valid", error);
        }
        long bits = 0;
        int high = 0;
        int count = tags.length;
        for (int tag : tags) {
            bits |= tag <= 64 ? 1L << (tag - 1) : 0;
            high += tag > 64 ? 1 : 0;
        }
        if (value != null) {
            bits |= tagNumber <= 64 ? 1L << (tagNumber - 1) : 0;
            high += tagNumber > 64 ? 1 : 0;
            count++;
        }
        if (count == 0) {
            return new byte[0];
        }
        Writer writer = new Writer(bytes.length + (value == null ? 0 : value.length()) + 6);
        writer.writeShort(high);
        writer.writeLong(bits);
        boolean isWritten = value == null || tagNumber <= 64;
        for (int tag : tags) {
            if (!isWritten && tag > tagNumber) {
                writer.writeShort(tagNumber);
                isWritten = true;
            }
            if (tag > 64) {
                writer.writeShort(tag);
            }
        }
        if (!isWritten) {
            writer.writeShort(tagNumber);
        }
        int ends = writer.reserve(4 * (count - 1));
        int index = 0;
        isWritten = value == null;
        for (int field = 0; field < tags.length; field++) {
            if (!isWritten && tags[field] > tagNumber) {
                index = startField(writer, ends, index);
                writer.writeBytes(value.toByteArray());
                isWritten = true;
            }
            index = startField(writer, ends, index);
            int start = Read.rangeStart(ranges[field]);
            writer.writeBytes(bytes, start, Read.rangeEnd(ranges[field]) - start);
        }
        if (!isWritten) {
            startField(writer, ends, index);
            writer.writeBytes(value.toByteArray());
        }
        return writer.toByteArray();
    }

    //
    // JSON
    //

    /**
     * Writes the unknown fields, as their tag numbers and their base-64 bytes.
     *
     * @param fields the unknown fields
     * @param writer the writer
     */
    public static void writeUnknownJson(List<UnknownField> fields, JsonWriter writer) {
        for (UnknownField field : fields) {
            writer.name(Integer.toString(field.tagNumber()));
            field.value().writeBase64(writer);
        }
    }

    /**
     * Reads the value of an unknown field from JSON, if its name is a tag number.
     *
     * <p>A name that isn't a tag number is skipped with its value. Duplicate unknown tags are
     * rejected by {@link #freezeJson(List, JsonReader)}.
     *
     * @param fields the unknown fields read before, or {@code null} if there are none
     * @param name the name
     * @param reader the reader
     * @return the unknown fields
     * @throws JsonException if the value is not base-64 text
     */
    public static List<UnknownField> readUnknownJson(
            List<UnknownField> fields, String name, JsonReader reader) throws JsonException {
        int tag = Json.parseTag(name);
        if (tag == 0) {
            reader.skipValue();
            return fields;
        }
        byte[] bytes = Json.readBase64(reader);
        List<UnknownField> list = fields == null ? new ArrayList<>(2) : fields;
        list.add(new UnknownField(tag, ByteList.wrap(bytes)));
        return list;
    }

    /**
     * Freezes the unknown fields read from JSON, in the order of their tag numbers, and rejects
     * repeated tags.
     *
     * @param fields the unknown fields, or {@code null} if there are none
     * @param reader the reader
     * @return the immutable list
     * @throws JsonException if two unknown fields have the same tag number
     */
    public static List<UnknownField> freezeJson(List<UnknownField> fields, JsonReader reader)
            throws JsonException {
        if (fields == null) {
            return List.of();
        }
        fields.sort(ORDER);
        for (int index = 1; index < fields.size(); index++) {
            int tag = fields.get(index).tagNumber();
            if (fields.get(index - 1).tagNumber() == tag) {
                throw Json.repeatedField(reader, Integer.toString(tag));
            }
        }
        return List.copyOf(fields);
    }

    //
    // Order
    //

    /**
     * Compares two encodings by their unsigned bytes, with an encoding before the ones it starts.
     *
     * @param a the first encoding
     * @param b the second encoding
     * @return the order of {@code a} to {@code b}
     */
    public static int compareBytes(byte[] a, byte[] b) {
        return Arrays.compareUnsigned(a, b);
    }

    /**
     * Compares the little-endian bytes of two numbers of the {@code size}.
     *
     * @param a the first number, of which the low bytes are compared
     * @param b the second number, of which the low bytes are compared
     * @param size the number of bytes, from 1 to 8
     * @return the order of the bytes of {@code a} to the bytes of {@code b}
     */
    public static int compareLittleEndian(long a, long b, int size) {
        long mask = size == 8 ? -1L : (1L << (8 * size)) - 1;
        return Long.compareUnsigned(Long.reverseBytes(a & mask), Long.reverseBytes(b & mask));
    }

    /**
     * Compares the headers of the encodings of two messages of a type, without writing them.
     *
     * <p>The header is the count of the high tag numbers, the bits, the high tag numbers and the
     * ends. With the same header, two messages have the same fields and every value but the last
     * has the same length in both. So their values are compared next, in the order of their tag
     * numbers.
     *
     * @param tags the tag numbers of the known fields, in order
     * @param a the lengths of the values of the known fields of the first message, or -1 for each
     *     absent field
     * @param aUnknown the unknown fields of the first message
     * @param b the lengths of the values of the known fields of the second message, or -1 for each
     *     absent field
     * @param bUnknown the unknown fields of the second message
     * @return the order of the header of {@code a} to the header of {@code b}
     */
    public static int compareHeaders(
            int[] tags,
            int[] a,
            List<UnknownField> aUnknown,
            int[] b,
            List<UnknownField> bUnknown) {
        long[] x = orderFields(tags, a, aUnknown);
        long[] y = orderFields(tags, b, bUnknown);
        if (x.length == 0 || y.length == 0) {
            return Integer.compare(Math.min(x.length, 1), Math.min(y.length, 1));
        }
        int order = compareLittleEndian(highCount(x), highCount(y), 2);
        if (order == 0) {
            order = compareLittleEndian(bits(x), bits(y), 8);
        }
        for (int index = 0; order == 0 && index < x.length; index++) {
            if (tag(x[index]) > 64) {
                order = compareLittleEndian(tag(x[index]), tag(y[index]), 2);
            }
        }
        long aEnd = 4L * (x.length - 1);
        long bEnd = aEnd;
        for (int index = 0; order == 0 && index < x.length - 1; index++) {
            aEnd += length(x[index]);
            bEnd += length(y[index]);
            order = compareLittleEndian(aEnd, bEnd, 4);
        }
        return order;
    }

    /**
     * Compares the values of the unknown fields with tag numbers above {@code from} and below
     * {@code to}, of two messages with the same header.
     *
     * @param a the unknown fields of the first message
     * @param b the unknown fields of the second message
     * @param from the tag number below them
     * @param to the tag number above them
     * @return the order of the values of {@code a} to the values of {@code b}
     * @see #compareHeaders
     */
    public static int compareUnknownValues(
            List<UnknownField> a, List<UnknownField> b, int from, int to) {
        int index = 0;
        for (UnknownField field : a) {
            if (field.tagNumber() > from && field.tagNumber() < to) {
                while (b.get(index).tagNumber() != field.tagNumber()) {
                    index++;
                }
                int order = field.value().compareUnsigned(b.get(index).value());
                if (order != 0) {
                    return order;
                }
            }
        }
        return 0;
    }

    /**
     * Compares the tag numbers of the cases of two variants, by their little-endian bytes.
     *
     * @param a the tag number of the first case
     * @param b the tag number of the second case
     * @return the order of the bytes of {@code a} to the bytes of {@code b}
     */
    public static int compareTags(int a, int b) {
        return compareLittleEndian(a, b, 2);
    }

    /**
     * Gets the fields of a message in the order of their tag numbers, as each tag number above the
     * length of its value.
     *
     * @param tags the tag numbers of the known fields, in order
     * @param lengths the lengths of the values of the known fields, or -1 for each absent field
     * @param unknown the unknown fields
     * @return the fields
     */
    private static long[] orderFields(int[] tags, int[] lengths, List<UnknownField> unknown) {
        int count = unknown.size();
        for (int length : lengths) {
            count += length < 0 ? 0 : 1;
        }
        long[] fields = new long[count];
        int known = 0;
        int index = 0;
        for (UnknownField field : unknown) {
            for (; known < tags.length && tags[known] < field.tagNumber(); known++) {
                if (lengths[known] >= 0) {
                    fields[index++] = field(tags[known], lengths[known]);
                }
            }
            fields[index++] = field(field.tagNumber(), field.value().size());
        }
        for (; known < tags.length; known++) {
            if (lengths[known] >= 0) {
                fields[index++] = field(tags[known], lengths[known]);
            }
        }
        return fields;
    }

    /**
     * Gets a field of the tag number with the length of its value.
     *
     * @param tag the tag number
     * @param length the length
     * @return the field
     */
    private static long field(int tag, int length) {
        return (long) tag << 32 | Integer.toUnsignedLong(length);
    }

    /**
     * Gets the tag number of a field.
     *
     * @param field the field
     * @return the tag number
     */
    private static int tag(long field) {
        return (int) (field >>> 32);
    }

    /**
     * Gets the length of the value of a field.
     *
     * @param field the field
     * @return the length
     */
    private static long length(long field) {
        return field & 0xFFFF_FFFFL;
    }

    /**
     * Gets the number of the fields with a tag number above 64.
     *
     * @param fields the fields
     * @return the number
     */
    private static int highCount(long[] fields) {
        int count = 0;
        for (long field : fields) {
            count += tag(field) > 64 ? 1 : 0;
        }
        return count;
    }

    /**
     * Gets the bits of the tag numbers of the fields, from 1 to 64.
     *
     * @param fields the fields
     * @return the bits, with the bit {@code n - 1} for the tag number {@code n}
     */
    private static long bits(long[] fields) {
        long bits = 0;
        for (long field : fields) {
            bits |= tag(field) <= 64 ? 1L << (tag(field) - 1) : 0;
        }
        return bits;
    }
}
