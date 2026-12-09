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
     * @param bytes the bytes
     * @param start the start of the message
     * @param end the end of the message
     * @param tagNumber the tag number
     * @return the range of the value, or -1 if the field is absent
     * @see Read#range(int, int)
     */
    public static long find(byte[] bytes, int start, int end, int tagNumber) {
        if (start == end) {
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
        int[] tags = new int[0];
        long[] ranges = new long[0];
        try {
            MessageReader fields = new MessageReader(bytes, 0, bytes.length);
            int count = 0;
            while (fields.next()) {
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
        int count = 0;
        for (int tag : tags) {
            if (tag != tagNumber) {
                bits |= tag <= 64 ? 1L << (tag - 1) : 0;
                high += tag > 64 ? 1 : 0;
                count++;
            }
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
            if (tag > 64 && tag != tagNumber) {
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
            if (tags[field] != tagNumber) {
                index = startField(writer, ends, index);
                int start = Read.rangeStart(ranges[field]);
                writer.writeBytes(bytes, start, Read.rangeEnd(ranges[field]) - start);
            }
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
     * <p>A name that isn't a tag number is skipped with its value.
     *
     * @param fields the unknown fields read before, or {@code null} if there are none
     * @param name the name
     * @param reader the reader
     * @return the unknown fields
     * @throws JsonException if the value is not base-64 text, or the field is repeated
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
        for (UnknownField field : list) {
            if (field.tagNumber() == tag) {
                throw Json.repeatedField(reader, name);
            }
        }
        list.add(new UnknownField(tag, ByteList.wrap(bytes)));
        return list;
    }

    /**
     * Freezes the unknown fields read from JSON, in the order of their tag numbers.
     *
     * @param fields the unknown fields, or {@code null} if there are none
     * @return the immutable list
     */
    public static List<UnknownField> freezeJson(List<UnknownField> fields) {
        if (fields == null) {
            return List.of();
        }
        fields.sort(ORDER);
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
}
