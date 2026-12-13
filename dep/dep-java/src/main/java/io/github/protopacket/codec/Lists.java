package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.DecodeException.Reason;
import io.github.protopacket.Writer;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;
import io.github.protopacket.json.JsonWriter;
import io.github.protopacket.types.BooleanList;
import io.github.protopacket.types.ByteList;
import io.github.protopacket.types.DoubleList;
import io.github.protopacket.types.FloatList;
import io.github.protopacket.types.IntList;
import io.github.protopacket.types.LongList;
import io.github.protopacket.types.ShortList;

import java.util.ArrayList;
import java.util.List;

/**
 * The codecs of the lists and the arrays of {@code bool} values, integers, {@code char} values and
 * floats, which store their elements without boxing.
 *
 * <p>The elements of a list or an array of {@code u8} values are written to JSON as base-64 text.
 */
public final class Lists {

    private Lists() {}

    /** The codec of a list of {@code bool} values. */
    public static final Codec<BooleanList> BOOL_LIST = boolList(-1);

    /** The codec of a list of {@code u8} values. */
    public static final Codec<ByteList> U8_LIST = u8List(-1);

    /** The codec of a list of {@code i8} values. */
    public static final Codec<ByteList> I8_LIST = byteList(Scalars.I8, -1);

    /** The codec of a list of {@code u16} values. */
    public static final Codec<ShortList> U16_LIST = shortList(Scalars.U16, -1);

    /** The codec of a list of {@code i16} values. */
    public static final Codec<ShortList> I16_LIST = shortList(Scalars.I16, -1);

    /** The codec of a list of {@code u32} values. */
    public static final Codec<IntList> U32_LIST = intList(Scalars.U32, -1);

    /** The codec of a list of {@code i32} values. */
    public static final Codec<IntList> I32_LIST = intList(Scalars.I32, -1);

    /** The codec of a list of {@code char} values. */
    public static final Codec<IntList> CHAR_LIST = intList(Scalars.CHAR, -1);

    /** The codec of a list of {@code u64} values. */
    public static final Codec<LongList> U64_LIST = longList(Scalars.U64, -1);

    /** The codec of a list of {@code i64} values. */
    public static final Codec<LongList> I64_LIST = longList(Scalars.I64, -1);

    /** The codec of a list of {@code f32} values. */
    public static final Codec<FloatList> F32_LIST = f32List(-1);

    /** The codec of a list of {@code f64} values. */
    public static final Codec<DoubleList> F64_LIST = f64List(-1);

    /**
     * Creates the codec of a list or an array of {@code bool} values.
     *
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    public static Codec<BooleanList> boolList(int length) {
        return new Packed<>(Scalars.BOOL, length) {
            @Override
            public int size() {
                return this.length < 0 ? VARIABLE : (this.length + 7) >>> 3;
            }

            @Override
            public void encode(BooleanList value, Writer writer) {
                if (this.length < 0) {
                    Bits.encodeList(value, writer);
                } else {
                    Containers.checkLength(value.size(), this.length);
                    Bits.encodeArray(value, writer);
                }
            }

            @Override
            public BooleanList decode(byte[] bytes, int start, int end, int levels)
                    throws DecodeException {
                if (this.length < 0) {
                    return Bits.decodeList(bytes, start, end);
                }
                return Bits.decodeArray(bytes, start, end, this.length);
            }

            @Override
            public void validate(byte[] bytes, int start, int end, int levels)
                    throws DecodeException {
                if (this.length < 0) {
                    Bits.checkList(bytes, start, end);
                } else {
                    Bits.checkArray(bytes, start, end, this.length);
                }
            }

            @Override
            void encodeAll(BooleanList value, Writer writer) {
                throw new UnsupportedOperationException();
            }

            @Override
            BooleanList decodeAll(byte[] bytes, int start, int count) {
                throw new UnsupportedOperationException();
            }

            @Override
            BooleanList copyOf(List<Boolean> values) {
                return BooleanList.copyOf(values);
            }
        };
    }

    /**
     * Creates the codec of a list or an array of {@code u8} values.
     *
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    public static Codec<ByteList> u8List(int length) {
        return new BytePacked(Scalars.U8, length) {
            @Override
            public void writeJson(ByteList value, JsonWriter writer) {
                value.writeBase64(writer);
            }

            @Override
            public ByteList readJson(JsonReader reader) throws JsonException {
                String text = reader.nextString();
                if (this.length >= 0) {
                    int decoded = Base64.decodedLength(text);
                    if (decoded < 0) {
                        throw reader.error("not base-64 text: " + text);
                    }
                    if (decoded != this.length) {
                        throw reader.error("an array of " + decoded + " bytes, not " + this.length);
                    }
                }
                byte[] bytes = Base64.decode(text);
                if (bytes == null) {
                    throw reader.error("not base-64 text: " + text);
                }
                return ByteList.wrap(bytes);
            }
        };
    }

    /**
     * Creates the codec of a list or an array of {@code i8} values.
     *
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    public static Codec<ByteList> i8List(int length) {
        return byteList(Scalars.I8, length);
    }

    /**
     * Creates the codec of a list or an array of bytes.
     *
     * @param element the codec of an element
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    private static Codec<ByteList> byteList(Codec<Byte> element, int length) {
        return new BytePacked(element, length);
    }

    /**
     * Creates the codec of a list or an array of {@code u16} values.
     *
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    public static Codec<ShortList> u16List(int length) {
        return shortList(Scalars.U16, length);
    }

    /**
     * Creates the codec of a list or an array of {@code i16} values.
     *
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    public static Codec<ShortList> i16List(int length) {
        return shortList(Scalars.I16, length);
    }

    /**
     * Creates the codec of a list or an array of 16-bit integers.
     *
     * @param element the codec of an element
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    private static Codec<ShortList> shortList(Codec<Short> element, int length) {
        return new Packed<>(element, length) {
            @Override
            void encodeAll(ShortList value, Writer writer) {
                for (int index = 0; index < value.size(); index++) {
                    writer.writeShort(value.getShort(index));
                }
            }

            @Override
            ShortList decodeAll(byte[] bytes, int start, int count) {
                short[] values = new short[count];
                for (int index = 0; index < count; index++) {
                    values[index] = Read.u16(bytes, start + 2 * index);
                }
                return ShortList.wrap(values);
            }

            @Override
            ShortList copyOf(List<Short> values) {
                return ShortList.copyOf(values);
            }
        };
    }

    /**
     * Creates the codec of a list or an array of {@code u32} values.
     *
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    public static Codec<IntList> u32List(int length) {
        return intList(Scalars.U32, length);
    }

    /**
     * Creates the codec of a list or an array of {@code i32} values.
     *
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    public static Codec<IntList> i32List(int length) {
        return intList(Scalars.I32, length);
    }

    /**
     * Creates the codec of a list or an array of {@code char} values.
     *
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    public static Codec<IntList> charList(int length) {
        return intList(Scalars.CHAR, length);
    }

    /**
     * Creates the codec of a list or an array of 32-bit integers or {@code char} values.
     *
     * @param element the codec of an element
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    private static Codec<IntList> intList(Codec<Integer> element, int length) {
        boolean isChar = element == Scalars.CHAR;
        return new Packed<>(element, length) {
            @Override
            void encodeAll(IntList value, Writer writer) {
                for (int index = 0; index < value.size(); index++) {
                    if (isChar) {
                        writer.writeChar(value.getInt(index));
                    } else {
                        writer.writeInt(value.getInt(index));
                    }
                }
            }

            @Override
            IntList decodeAll(byte[] bytes, int start, int count) throws DecodeException {
                int[] values = new int[count];
                for (int index = 0; index < count; index++) {
                    values[index] =
                            isChar
                                    ? Read.character(bytes, start + 4 * index)
                                    : Read.u32(bytes, start + 4 * index);
                }
                return IntList.wrap(values);
            }

            @Override
            void checkAll(byte[] bytes, int start, int count) throws DecodeException {
                if (isChar) {
                    for (int index = 0; index < count; index++) {
                        Read.character(bytes, start + 4 * index);
                    }
                }
            }

            @Override
            IntList copyOf(List<Integer> values) {
                return IntList.copyOf(values);
            }
        };
    }

    /**
     * Creates the codec of a list or an array of {@code u64} values.
     *
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    public static Codec<LongList> u64List(int length) {
        return longList(Scalars.U64, length);
    }

    /**
     * Creates the codec of a list or an array of {@code i64} values.
     *
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    public static Codec<LongList> i64List(int length) {
        return longList(Scalars.I64, length);
    }

    /**
     * Creates the codec of a list or an array of 64-bit integers.
     *
     * @param element the codec of an element
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    private static Codec<LongList> longList(Codec<Long> element, int length) {
        return new Packed<>(element, length) {
            @Override
            void encodeAll(LongList value, Writer writer) {
                for (int index = 0; index < value.size(); index++) {
                    writer.writeLong(value.getLong(index));
                }
            }

            @Override
            LongList decodeAll(byte[] bytes, int start, int count) {
                long[] values = new long[count];
                for (int index = 0; index < count; index++) {
                    values[index] = Read.u64(bytes, start + 8 * index);
                }
                return LongList.wrap(values);
            }

            @Override
            LongList copyOf(List<Long> values) {
                return LongList.copyOf(values);
            }
        };
    }

    /**
     * Creates the codec of a list or an array of {@code f32} values.
     *
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    public static Codec<FloatList> f32List(int length) {
        return new Packed<>(Scalars.F32, length) {
            @Override
            void encodeAll(FloatList value, Writer writer) {
                for (int index = 0; index < value.size(); index++) {
                    writer.writeFloat(value.getFloat(index));
                }
            }

            @Override
            FloatList decodeAll(byte[] bytes, int start, int count) throws DecodeException {
                float[] values = new float[count];
                for (int index = 0; index < count; index++) {
                    values[index] = Read.f32(bytes, start + 4 * index);
                }
                return FloatList.wrap(values);
            }

            @Override
            void checkAll(byte[] bytes, int start, int count) throws DecodeException {
                for (int index = 0; index < count; index++) {
                    Read.f32(bytes, start + 4 * index);
                }
            }

            @Override
            FloatList copyOf(List<Float> values) {
                return FloatList.copyOf(values);
            }
        };
    }

    /**
     * Creates the codec of a list or an array of {@code f64} values.
     *
     * @param length the length of an array, or -1 for a list
     * @return the codec
     */
    public static Codec<DoubleList> f64List(int length) {
        return new Packed<>(Scalars.F64, length) {
            @Override
            void encodeAll(DoubleList value, Writer writer) {
                for (int index = 0; index < value.size(); index++) {
                    writer.writeDouble(value.getDouble(index));
                }
            }

            @Override
            DoubleList decodeAll(byte[] bytes, int start, int count) throws DecodeException {
                double[] values = new double[count];
                for (int index = 0; index < count; index++) {
                    values[index] = Read.f64(bytes, start + 8 * index);
                }
                return DoubleList.wrap(values);
            }

            @Override
            void checkAll(byte[] bytes, int start, int count) throws DecodeException {
                for (int index = 0; index < count; index++) {
                    Read.f64(bytes, start + 8 * index);
                }
            }

            @Override
            DoubleList copyOf(List<Double> values) {
                return DoubleList.copyOf(values);
            }
        };
    }

    /** The codec of a list or an array of bytes. */
    private static class BytePacked extends Packed<Byte, ByteList> {

        /**
         * Creates a new codec of a list or an array of bytes.
         *
         * @param element the codec of an element
         * @param length the length of an array, or -1 for a list
         */
        BytePacked(Codec<Byte> element, int length) {
            super(element, length);
        }

        @Override
        void encodeAll(ByteList value, Writer writer) {
            value.writeTo(writer);
        }

        @Override
        ByteList decodeAll(byte[] bytes, int start, int count) {
            return ByteList.copyOf(bytes, start, start + count);
        }

        @Override
        ByteList copyOf(List<Byte> values) {
            return ByteList.copyOf(values);
        }
    }

    /**
     * The codec of a list or an array of fixed-size elements, which are stored back to back.
     *
     * @param <E> the type of an element
     * @param <L> the type of a list
     */
    private abstract static class Packed<E, L extends List<E>> implements Codec<L> {

        /** The codec of an element. */
        final Codec<E> element;

        /** The length of an array, or -1 for a list. */
        final int length;

        /**
         * Creates a new codec of a list or an array of fixed-size elements.
         *
         * @param element the codec of an element
         * @param length the length of an array, or -1 for a list
         */
        Packed(Codec<E> element, int length) {
            this.element = element;
            this.length = length;
        }

        /**
         * Encodes the elements, back to back.
         *
         * @param value the elements
         * @param writer the writer
         */
        abstract void encodeAll(L value, Writer writer);

        /**
         * Decodes the elements, which are there.
         *
         * @param bytes the bytes
         * @param start the start of the first element
         * @param count the number of elements
         * @return the elements
         * @throws DecodeException if an element is not valid
         */
        abstract L decodeAll(byte[] bytes, int start, int count) throws DecodeException;

        /**
         * Copies the boxed elements.
         *
         * @param values the elements
         * @return the list
         */
        abstract L copyOf(List<E> values);

        /**
         * Checks the elements, which are there, without decoding them.
         *
         * <p>An integer needs no check, since all of its bits are a value.
         *
         * @param bytes the bytes
         * @param start the start of the first element
         * @param count the number of elements
         * @throws DecodeException if an element is not valid
         */
        void checkAll(byte[] bytes, int start, int count) throws DecodeException {}

        @Override
        public int size() {
            return this.length < 0
                    ? VARIABLE
                    : Math.multiplyExact(this.length, this.element.size());
        }

        @Override
        public void encode(L value, Writer writer) {
            if (this.length >= 0) {
                Containers.checkLength(value.size(), this.length);
            }
            encodeAll(value, writer);
        }

        @Override
        public L decode(byte[] bytes, int start, int end, int levels) throws DecodeException {
            int size = this.element.size();
            if (this.length >= 0) {
                Read.checkSize(start, end, Math.multiplyExact(this.length, size));
            } else if ((end - start) % size != 0) {
                throw new DecodeException(Reason.INVALID_LIST);
            }
            return decodeAll(bytes, start, (end - start) / size);
        }

        @Override
        public void validate(byte[] bytes, int start, int end, int levels) throws DecodeException {
            int size = this.element.size();
            if (this.length >= 0) {
                Read.checkSize(start, end, Math.multiplyExact(this.length, size));
            } else if ((end - start) % size != 0) {
                throw new DecodeException(Reason.INVALID_LIST);
            }
            checkAll(bytes, start, (end - start) / size);
        }

        @Override
        public int compare(L a, L b) {
            int common = Math.min(a.size(), b.size());
            for (int index = 0; index < common; index++) {
                int order = this.element.compare(a.get(index), b.get(index));
                if (order != 0) {
                    return order;
                }
            }
            return Integer.compare(a.size(), b.size());
        }

        @Override
        public void format(L value, StringBuilder text) {
            Containers.formatAll(value, this.element, text);
        }

        @Override
        public void writeJson(L value, JsonWriter writer) {
            writer.beginArray();
            for (int index = 0; index < value.size(); index++) {
                this.element.writeJson(value.get(index), writer);
            }
            writer.endArray();
        }

        @Override
        public L readJson(JsonReader reader) throws JsonException {
            List<E> values = new ArrayList<>();
            reader.beginArray();
            while (reader.hasNext()) {
                if (this.length >= 0 && values.size() == this.length) {
                    throw reader.error("an array with more than " + this.length + " elements");
                }
                values.add(this.element.readJson(reader));
            }
            reader.endArray();
            if (this.length >= 0 && values.size() != this.length) {
                throw reader.error(
                        "an array of " + values.size() + " elements, not " + this.length);
            }
            return copyOf(values);
        }
    }
}
