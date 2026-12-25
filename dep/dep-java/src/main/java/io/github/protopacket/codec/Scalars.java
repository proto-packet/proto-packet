package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.DecodeException.Reason;
import io.github.protopacket.Writer;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;
import io.github.protopacket.json.JsonWriter;
import io.github.protopacket.types.Bitset;
import io.github.protopacket.types.Date;
import io.github.protopacket.types.Duration;
import io.github.protopacket.types.Float128;
import io.github.protopacket.types.Float16;
import io.github.protopacket.types.Int128;
import io.github.protopacket.types.Microtime;
import io.github.protopacket.types.Millitime;
import io.github.protopacket.types.Nanotime;
import io.github.protopacket.types.Probability16;
import io.github.protopacket.types.Probability32;
import io.github.protopacket.types.Probability8;
import io.github.protopacket.types.TimeOfDay;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.UUID;

/** The codecs of the scalar types, of their boxed Java values. */
public final class Scalars {

    private Scalars() {}

    /** The codec of a {@code bool}. */
    public static final Codec<Boolean> BOOL =
            new Fixed<>(1) {
                @Override
                public void encode(Boolean value, Writer writer) {
                    writer.writeByte(value ? 1 : 0);
                }

                @Override
                public Boolean read(byte[] bytes, int offset) throws DecodeException {
                    return Read.bool(bytes, offset);
                }

                @Override
                public int compare(Boolean a, Boolean b) {
                    return Boolean.compare(a, b);
                }

                @Override
                public void writeJson(Boolean value, JsonWriter writer) {
                    writer.value((boolean) value);
                }

                @Override
                public Boolean readJson(JsonReader reader) throws JsonException {
                    return reader.nextBoolean();
                }

                @Override
                public boolean isBit() {
                    return true;
                }

                @Override
                public boolean toBit(Boolean value) {
                    return value;
                }

                @Override
                public Boolean ofBit(boolean bit) {
                    return bit;
                }
            };

    /** The codec of a {@code u8}. */
    public static final Codec<Byte> U8 =
            new Fixed<>(1) {
                @Override
                public void encode(Byte value, Writer writer) {
                    writer.writeByte(value);
                }

                @Override
                public Byte read(byte[] bytes, int offset) {
                    return bytes[offset];
                }

                @Override
                public int compare(Byte a, Byte b) {
                    return Byte.compareUnsigned(a, b);
                }

                @Override
                public void format(Byte value, StringBuilder text) {
                    text.append(Byte.toUnsignedInt(value));
                }

                @Override
                public void writeJson(Byte value, JsonWriter writer) {
                    writer.value(Byte.toUnsignedInt(value));
                }

                @Override
                public Byte readJson(JsonReader reader) throws JsonException {
                    return (byte) Json.readInt(reader, 0, 0xFF);
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(Byte value) {
                    return Integer.toString(Byte.toUnsignedInt(value));
                }

                @Override
                public Byte fromKey(String key, JsonReader reader) throws JsonException {
                    return (byte) Json.keyInt(reader, key, 0, 0xFF);
                }
            };

    /** The codec of a {@code u16}. */
    public static final Codec<Short> U16 =
            new Fixed<>(2) {
                @Override
                public void encode(Short value, Writer writer) {
                    writer.writeShort(value);
                }

                @Override
                public Short read(byte[] bytes, int offset) {
                    return Read.u16(bytes, offset);
                }

                @Override
                public int compare(Short a, Short b) {
                    return Short.compareUnsigned(a, b);
                }

                @Override
                public void format(Short value, StringBuilder text) {
                    text.append(Short.toUnsignedInt(value));
                }

                @Override
                public void writeJson(Short value, JsonWriter writer) {
                    writer.value(Short.toUnsignedInt(value));
                }

                @Override
                public Short readJson(JsonReader reader) throws JsonException {
                    return (short) Json.readInt(reader, 0, 0xFFFF);
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(Short value) {
                    return Integer.toString(Short.toUnsignedInt(value));
                }

                @Override
                public Short fromKey(String key, JsonReader reader) throws JsonException {
                    return (short) Json.keyInt(reader, key, 0, 0xFFFF);
                }
            };

    /** The codec of a {@code u32}. */
    public static final Codec<Integer> U32 =
            new Fixed<>(4) {
                @Override
                public void encode(Integer value, Writer writer) {
                    writer.writeInt(value);
                }

                @Override
                public Integer read(byte[] bytes, int offset) {
                    return Read.u32(bytes, offset);
                }

                @Override
                public int compare(Integer a, Integer b) {
                    return Integer.compareUnsigned(a, b);
                }

                @Override
                public void format(Integer value, StringBuilder text) {
                    text.append(Integer.toUnsignedLong(value));
                }

                @Override
                public void writeJson(Integer value, JsonWriter writer) {
                    writer.value(Integer.toUnsignedLong(value));
                }

                @Override
                public Integer readJson(JsonReader reader) throws JsonException {
                    return (int) Json.readInt(reader, 0, 0xFFFF_FFFFL);
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(Integer value) {
                    return Integer.toUnsignedString(value);
                }

                @Override
                public Integer fromKey(String key, JsonReader reader) throws JsonException {
                    return (int) Json.keyInt(reader, key, 0, 0xFFFF_FFFFL);
                }
            };

    /** The codec of a {@code u64}. */
    public static final Codec<Long> U64 =
            new Fixed<>(8) {
                @Override
                public void encode(Long value, Writer writer) {
                    writer.writeLong(value);
                }

                @Override
                public Long read(byte[] bytes, int offset) {
                    return Read.u64(bytes, offset);
                }

                @Override
                public int compare(Long a, Long b) {
                    return Long.compareUnsigned(a, b);
                }

                @Override
                public void format(Long value, StringBuilder text) {
                    text.append(Long.toUnsignedString(value));
                }

                @Override
                public void writeJson(Long value, JsonWriter writer) {
                    writer.value(Long.toUnsignedString(value));
                }

                @Override
                public Long readJson(JsonReader reader) throws JsonException {
                    return Json.readU64(reader);
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(Long value) {
                    return Long.toUnsignedString(value);
                }

                @Override
                public Long fromKey(String key, JsonReader reader) throws JsonException {
                    return Json.keyU64(reader, key);
                }
            };

    /** The codec of a {@code u128}. */
    public static final Codec<Int128> U128 =
            new Fixed<>(16) {
                @Override
                public void encode(Int128 value, Writer writer) {
                    writer.writeInt128(value);
                }

                @Override
                public Int128 read(byte[] bytes, int offset) {
                    return Read.u128(bytes, offset);
                }

                @Override
                public int compare(Int128 a, Int128 b) {
                    return Int128.compareUnsigned(a, b);
                }

                @Override
                public void format(Int128 value, StringBuilder text) {
                    text.append(value.toUnsignedString());
                }

                @Override
                public void writeJson(Int128 value, JsonWriter writer) {
                    writer.value(value.toUnsignedString());
                }

                @Override
                public Int128 readJson(JsonReader reader) throws JsonException {
                    return Json.readU128(reader);
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(Int128 value) {
                    return value.toUnsignedString();
                }

                @Override
                public Int128 fromKey(String key, JsonReader reader) throws JsonException {
                    return Json.keyU128(reader, key);
                }
            };

    /** The codec of an {@code i8}. */
    public static final Codec<Byte> I8 =
            new Fixed<>(1) {
                @Override
                public void encode(Byte value, Writer writer) {
                    writer.writeByte(value);
                }

                @Override
                public Byte read(byte[] bytes, int offset) {
                    return bytes[offset];
                }

                @Override
                public int compare(Byte a, Byte b) {
                    return Byte.compare(a, b);
                }

                @Override
                public void writeJson(Byte value, JsonWriter writer) {
                    writer.value((long) value);
                }

                @Override
                public Byte readJson(JsonReader reader) throws JsonException {
                    return (byte) Json.readInt(reader, Byte.MIN_VALUE, Byte.MAX_VALUE);
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(Byte value) {
                    return Byte.toString(value);
                }

                @Override
                public Byte fromKey(String key, JsonReader reader) throws JsonException {
                    return (byte) Json.keyInt(reader, key, Byte.MIN_VALUE, Byte.MAX_VALUE);
                }
            };

    /** The codec of an {@code i16}. */
    public static final Codec<Short> I16 =
            new Fixed<>(2) {
                @Override
                public void encode(Short value, Writer writer) {
                    writer.writeShort(value);
                }

                @Override
                public Short read(byte[] bytes, int offset) {
                    return Read.u16(bytes, offset);
                }

                @Override
                public int compare(Short a, Short b) {
                    return Short.compare(a, b);
                }

                @Override
                public void writeJson(Short value, JsonWriter writer) {
                    writer.value((long) value);
                }

                @Override
                public Short readJson(JsonReader reader) throws JsonException {
                    return (short) Json.readInt(reader, Short.MIN_VALUE, Short.MAX_VALUE);
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(Short value) {
                    return Short.toString(value);
                }

                @Override
                public Short fromKey(String key, JsonReader reader) throws JsonException {
                    return (short) Json.keyInt(reader, key, Short.MIN_VALUE, Short.MAX_VALUE);
                }
            };

    /** The codec of an {@code i32}. */
    public static final Codec<Integer> I32 =
            new Fixed<>(4) {
                @Override
                public void encode(Integer value, Writer writer) {
                    writer.writeInt(value);
                }

                @Override
                public Integer read(byte[] bytes, int offset) {
                    return Read.u32(bytes, offset);
                }

                @Override
                public int compare(Integer a, Integer b) {
                    return Integer.compare(a, b);
                }

                @Override
                public void writeJson(Integer value, JsonWriter writer) {
                    writer.value((long) value);
                }

                @Override
                public Integer readJson(JsonReader reader) throws JsonException {
                    return (int) Json.readInt(reader, Integer.MIN_VALUE, Integer.MAX_VALUE);
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(Integer value) {
                    return Integer.toString(value);
                }

                @Override
                public Integer fromKey(String key, JsonReader reader) throws JsonException {
                    return (int) Json.keyInt(reader, key, Integer.MIN_VALUE, Integer.MAX_VALUE);
                }
            };

    /** The codec of an {@code i64}. */
    public static final Codec<Long> I64 =
            new Fixed<>(8) {
                @Override
                public void encode(Long value, Writer writer) {
                    writer.writeLong(value);
                }

                @Override
                public Long read(byte[] bytes, int offset) {
                    return Read.u64(bytes, offset);
                }

                @Override
                public int compare(Long a, Long b) {
                    return Long.compare(a, b);
                }

                @Override
                public void writeJson(Long value, JsonWriter writer) {
                    writer.value(Long.toString(value));
                }

                @Override
                public Long readJson(JsonReader reader) throws JsonException {
                    return Json.readI64(reader);
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(Long value) {
                    return Long.toString(value);
                }

                @Override
                public Long fromKey(String key, JsonReader reader) throws JsonException {
                    return Json.keyI64(reader, key);
                }
            };

    /** The codec of an {@code i128}. */
    public static final Codec<Int128> I128 =
            new Fixed<>(16) {
                @Override
                public void encode(Int128 value, Writer writer) {
                    writer.writeInt128(value);
                }

                @Override
                public Int128 read(byte[] bytes, int offset) {
                    return Read.u128(bytes, offset);
                }

                @Override
                public int compare(Int128 a, Int128 b) {
                    return Int128.compare(a, b);
                }

                @Override
                public void writeJson(Int128 value, JsonWriter writer) {
                    writer.value(value.toString());
                }

                @Override
                public Int128 readJson(JsonReader reader) throws JsonException {
                    return Json.readI128(reader);
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(Int128 value) {
                    return value.toString();
                }

                @Override
                public Int128 fromKey(String key, JsonReader reader) throws JsonException {
                    return Json.keyI128(reader, key);
                }
            };

    /** The codec of an {@code f32}. */
    public static final Codec<Float> F32 =
            new Fixed<>(4) {
                @Override
                public void encode(Float value, Writer writer) {
                    writer.writeFloat(value);
                }

                @Override
                public Float read(byte[] bytes, int offset) throws DecodeException {
                    return Read.f32(bytes, offset);
                }

                @Override
                public int compare(Float a, Float b) {
                    return Floats.compare(a, b);
                }

                @Override
                public boolean equal(Float a, Float b) {
                    return Floats.compare(a, b) == 0;
                }

                @Override
                public int hash(Float value) {
                    return Floats.hash(value);
                }

                @Override
                public void format(Float value, StringBuilder text) {
                    text.append(Floats.normalize(value));
                }

                @Override
                public void writeJson(Float value, JsonWriter writer) {
                    writer.value(Floats.normalize(value));
                }

                @Override
                public Float readJson(JsonReader reader) throws JsonException {
                    return Floats.normalize(Json.readF32(reader));
                }
            };

    /** The codec of an {@code f64}. */
    public static final Codec<Double> F64 =
            new Fixed<>(8) {
                @Override
                public void encode(Double value, Writer writer) {
                    writer.writeDouble(value);
                }

                @Override
                public Double read(byte[] bytes, int offset) throws DecodeException {
                    return Read.f64(bytes, offset);
                }

                @Override
                public int compare(Double a, Double b) {
                    return Floats.compare(a, b);
                }

                @Override
                public boolean equal(Double a, Double b) {
                    return Floats.compare(a, b) == 0;
                }

                @Override
                public int hash(Double value) {
                    return Floats.hash(value);
                }

                @Override
                public void format(Double value, StringBuilder text) {
                    text.append(Floats.normalize(value));
                }

                @Override
                public void writeJson(Double value, JsonWriter writer) {
                    writer.value(Floats.normalize(value));
                }

                @Override
                public Double readJson(JsonReader reader) throws JsonException {
                    return Floats.normalize(Json.readF64(reader));
                }
            };

    /** The codec of an {@code f16}. */
    public static final Codec<Float16> F16 =
            new Fixed<>(2) {
                @Override
                public void encode(Float16 value, Writer writer) {
                    writer.writeShort(value.bits());
                }

                @Override
                public Float16 read(byte[] bytes, int offset) throws DecodeException {
                    short bits = Read.u16(bytes, offset);
                    if (!Float16.isValidBits(bits)) {
                        throw new DecodeException(Reason.INVALID_FLOAT);
                    }
                    return Float16.ofBits(bits);
                }

                @Override
                public int compare(Float16 a, Float16 b) {
                    return a.compareTo(b);
                }

                @Override
                public void writeJson(Float16 value, JsonWriter writer) {
                    writer.value(value.toShortestDouble());
                }

                @Override
                public Float16 readJson(JsonReader reader) throws JsonException {
                    return Json.readF16(reader);
                }
            };

    /** The codec of an {@code f128}. */
    public static final Codec<Float128> F128 =
            new Fixed<>(16) {
                @Override
                public void encode(Float128 value, Writer writer) {
                    writer.writeLong(value.low());
                    writer.writeLong(value.high());
                }

                @Override
                public Float128 read(byte[] bytes, int offset) throws DecodeException {
                    long low = Read.u64(bytes, offset);
                    long high = Read.u64(bytes, offset + 8);
                    if (!Float128.isValidBits(high, low)) {
                        throw new DecodeException(Reason.INVALID_FLOAT);
                    }
                    return Float128.ofBits(high, low);
                }

                @Override
                public int compare(Float128 a, Float128 b) {
                    return a.compareTo(b);
                }

                @Override
                public void writeJson(Float128 value, JsonWriter writer) {
                    writer.value(value.toString());
                }

                @Override
                public Float128 readJson(JsonReader reader) throws JsonException {
                    return Json.readF128(reader);
                }
            };

    /**
     * Gets the codec of a {@code fixed<P, S>}, which is created once.
     *
     * @param precision the number of digits {@code P}
     * @param scale the number of digits after the point {@code S}
     * @return the codec
     */
    public static Codec<BigDecimal> fixed(int precision, int scale) {
        return Fixeds.codec(precision, scale);
    }

    /** The codec of a {@code p8}. */
    public static final Codec<Probability8> P8 =
            new Fixed<>(1) {
                @Override
                public void encode(Probability8 value, Writer writer) {
                    writer.writeByte(value.bits());
                }

                @Override
                public Probability8 read(byte[] bytes, int offset) {
                    return new Probability8(bytes[offset]);
                }

                @Override
                public int compare(Probability8 a, Probability8 b) {
                    return a.compareTo(b);
                }

                @Override
                public void writeJson(Probability8 value, JsonWriter writer) {
                    writer.value(value.toDouble());
                }

                @Override
                public Probability8 readJson(JsonReader reader) throws JsonException {
                    return Probability8.of(Json.readProbability(reader));
                }
            };

    /** The codec of a {@code p16}. */
    public static final Codec<Probability16> P16 =
            new Fixed<>(2) {
                @Override
                public void encode(Probability16 value, Writer writer) {
                    writer.writeShort(value.bits());
                }

                @Override
                public Probability16 read(byte[] bytes, int offset) {
                    return new Probability16(Read.u16(bytes, offset));
                }

                @Override
                public int compare(Probability16 a, Probability16 b) {
                    return a.compareTo(b);
                }

                @Override
                public void writeJson(Probability16 value, JsonWriter writer) {
                    writer.value(value.toDouble());
                }

                @Override
                public Probability16 readJson(JsonReader reader) throws JsonException {
                    return Probability16.of(Json.readProbability(reader));
                }
            };

    /** The codec of a {@code p32}. */
    public static final Codec<Probability32> P32 =
            new Fixed<>(4) {
                @Override
                public void encode(Probability32 value, Writer writer) {
                    writer.writeInt(value.bits());
                }

                @Override
                public Probability32 read(byte[] bytes, int offset) {
                    return new Probability32(Read.u32(bytes, offset));
                }

                @Override
                public int compare(Probability32 a, Probability32 b) {
                    return a.compareTo(b);
                }

                @Override
                public void writeJson(Probability32 value, JsonWriter writer) {
                    writer.value(value.toDouble());
                }

                @Override
                public Probability32 readJson(JsonReader reader) throws JsonException {
                    return Probability32.of(Json.readProbability(reader));
                }
            };

    /**
     * The codec of a {@code bigint}.
     *
     * <p>A {@code bigint} is encoded as its fewest little-endian two's complement bytes, and 0 has
     * no bytes.
     */
    public static final Codec<BigInteger> BIG_INT =
            new Codec<>() {
                @Override
                public int size() {
                    return VARIABLE;
                }

                @Override
                public void encode(BigInteger value, Writer writer) {
                    if (value.signum() == 0) {
                        return;
                    }
                    byte[] bigEndian = value.toByteArray();
                    byte[] bytes = new byte[bigEndian.length];
                    for (int index = 0; index < bytes.length; index++) {
                        bytes[index] = bigEndian[bigEndian.length - 1 - index];
                    }
                    writer.writeBytes(bytes);
                }

                @Override
                public BigInteger decode(byte[] bytes, int start, int end, int levels)
                        throws DecodeException {
                    validate(bytes, start, end, levels);
                    if (start == end) {
                        return BigInteger.ZERO;
                    }
                    byte[] bigEndian = new byte[end - start];
                    for (int index = 0; index < bigEndian.length; index++) {
                        bigEndian[index] = bytes[end - 1 - index];
                    }
                    return new BigInteger(bigEndian);
                }

                @Override
                public void validate(byte[] bytes, int start, int end, int levels)
                        throws DecodeException {
                    if (start == end) {
                        return;
                    }
                    byte last = bytes[end - 1];
                    boolean isExtra =
                            end - start == 1
                                    ? last == 0
                                    : (last == 0 && bytes[end - 2] >= 0)
                                            || (last == -1 && bytes[end - 2] < 0);
                    if (isExtra) {
                        throw new DecodeException(Reason.INVALID_BIG_INT);
                    }
                }

                @Override
                public int compare(BigInteger a, BigInteger b) {
                    return a.compareTo(b);
                }

                @Override
                public void writeJson(BigInteger value, JsonWriter writer) {
                    writer.value(Json.bigIntText(value));
                }

                @Override
                public BigInteger readJson(JsonReader reader) throws JsonException {
                    return Json.readBigInt(reader);
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(BigInteger value) {
                    return Json.bigIntText(value);
                }

                @Override
                public BigInteger fromKey(String key, JsonReader reader) throws JsonException {
                    return Json.keyBigInt(reader, key);
                }
            };

    /** The codec of a {@code char}, as its code point. */
    public static final Codec<Integer> CHAR =
            new Fixed<>(4) {
                @Override
                public void encode(Integer value, Writer writer) {
                    writer.writeChar(value);
                }

                @Override
                public Integer read(byte[] bytes, int offset) throws DecodeException {
                    return Read.character(bytes, offset);
                }

                @Override
                public int compare(Integer a, Integer b) {
                    return Integer.compare(a, b);
                }

                @Override
                public void format(Integer value, StringBuilder text) {
                    text.appendCodePoint(value);
                }

                @Override
                public void writeJson(Integer value, JsonWriter writer) {
                    writer.value(Character.toString(value));
                }

                @Override
                public Integer readJson(JsonReader reader) throws JsonException {
                    return Json.readChar(reader);
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(Integer value) {
                    return Character.toString(value);
                }

                @Override
                public Integer fromKey(String key, JsonReader reader) throws JsonException {
                    return Json.keyChar(reader, key);
                }
            };

    /** The codec of a {@code uuid}. */
    public static final Codec<UUID> UUID_CODEC =
            new Fixed<>(16) {
                @Override
                public void encode(UUID value, Writer writer) {
                    writer.writeUuid(value);
                }

                @Override
                public UUID read(byte[] bytes, int offset) {
                    return Read.uuid(bytes, offset);
                }

                @Override
                public int compare(UUID a, UUID b) {
                    int high =
                            Long.compareUnsigned(
                                    a.getMostSignificantBits(), b.getMostSignificantBits());
                    if (high != 0) {
                        return high;
                    }
                    return Long.compareUnsigned(
                            a.getLeastSignificantBits(), b.getLeastSignificantBits());
                }

                @Override
                public void writeJson(UUID value, JsonWriter writer) {
                    writer.value(value.toString());
                }

                @Override
                public UUID readJson(JsonReader reader) throws JsonException {
                    return Json.readUuid(reader);
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(UUID value) {
                    return value.toString();
                }

                @Override
                public UUID fromKey(String key, JsonReader reader) throws JsonException {
                    return Json.keyUuid(reader, key);
                }
            };

    /** The codec of a {@code string}. */
    public static final Codec<String> STRING =
            new Codec<>() {
                @Override
                public int size() {
                    return VARIABLE;
                }

                @Override
                public void encode(String value, Writer writer) {
                    writer.writeString(value);
                }

                @Override
                public String decode(byte[] bytes, int start, int end, int levels)
                        throws DecodeException {
                    return Read.string(bytes, start, end);
                }

                @Override
                public void validate(byte[] bytes, int start, int end, int levels)
                        throws DecodeException {
                    Read.checkString(bytes, start, end);
                }

                @Override
                public int encodedLength(String value) {
                    return Strings.utf8Length(value);
                }

                @Override
                public int compare(String a, String b) {
                    return Strings.compare(a, b);
                }

                @Override
                public int compareEncoded(String a, String b) {
                    return Strings.compare(a, b);
                }

                @Override
                public void writeJson(String value, JsonWriter writer) {
                    writer.value(value);
                }

                @Override
                public String readJson(JsonReader reader) throws JsonException {
                    return reader.nextString();
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(String value) {
                    return value;
                }

                @Override
                public String fromKey(String key, JsonReader reader) {
                    return key;
                }
            };

    /** The codec of a {@code bitset}. */
    public static final Codec<Bitset> BITSET =
            new Codec<>() {
                @Override
                public int size() {
                    return VARIABLE;
                }

                @Override
                public void encode(Bitset value, Writer writer) {
                    Bits.encodeBitset(value, writer);
                }

                @Override
                public Bitset decode(byte[] bytes, int start, int end, int levels)
                        throws DecodeException {
                    return Bits.decodeBitset(bytes, start, end);
                }

                @Override
                public int compare(Bitset a, Bitset b) {
                    return a.compareTo(b);
                }

                @Override
                public void writeJson(Bitset value, JsonWriter writer) {
                    writer.beginArray();
                    for (int index = 0; index < value.length(); index++) {
                        writer.value(value.get(index));
                    }
                    writer.endArray();
                }

                @Override
                public Bitset readJson(JsonReader reader) throws JsonException {
                    return Bitset.of(Bits.readBools(reader));
                }
            };

    /** The codec of a {@code date}. */
    public static final Codec<Date> DATE =
            new Fixed<>(4) {
                @Override
                public void encode(Date value, Writer writer) {
                    writer.writeInt(value.days());
                }

                @Override
                public Date read(byte[] bytes, int offset) {
                    return new Date(Read.u32(bytes, offset));
                }

                @Override
                public int compare(Date a, Date b) {
                    return a.compareTo(b);
                }

                @Override
                public void writeJson(Date value, JsonWriter writer) {
                    writer.value(value.toString());
                }

                @Override
                public Date readJson(JsonReader reader) throws JsonException {
                    return new Date(Json.readDate(reader));
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(Date value) {
                    return value.toString();
                }

                @Override
                public Date fromKey(String key, JsonReader reader) throws JsonException {
                    return new Date(Json.keyDate(reader, key));
                }
            };

    /** The codec of a {@code timeofday}. */
    public static final Codec<TimeOfDay> TIME_OF_DAY =
            new Fixed<>(8) {
                @Override
                public void encode(TimeOfDay value, Writer writer) {
                    writer.writeLong(value.nanos());
                }

                @Override
                public TimeOfDay read(byte[] bytes, int offset) throws DecodeException {
                    return new TimeOfDay(Read.timeOfDay(bytes, offset));
                }

                @Override
                public int compare(TimeOfDay a, TimeOfDay b) {
                    return a.compareTo(b);
                }

                @Override
                public void writeJson(TimeOfDay value, JsonWriter writer) {
                    writer.value(value.toString());
                }

                @Override
                public TimeOfDay readJson(JsonReader reader) throws JsonException {
                    return new TimeOfDay(Json.readTimeOfDay(reader));
                }

                @Override
                public boolean isTextKey() {
                    return true;
                }

                @Override
                public String toKey(TimeOfDay value) {
                    return value.toString();
                }

                @Override
                public TimeOfDay fromKey(String key, JsonReader reader) throws JsonException {
                    return new TimeOfDay(Json.keyTimeOfDay(reader, key));
                }
            };

    /** The codec of a {@code nanotime}. */
    public static final Codec<Nanotime> NANOTIME =
            new TimeCodec<>() {
                @Override
                long value(Nanotime value) {
                    return value.nanos();
                }

                @Override
                Nanotime of(long value) {
                    return new Nanotime(value);
                }
            };

    /** The codec of a {@code microtime}. */
    public static final Codec<Microtime> MICROTIME =
            new TimeCodec<>() {
                @Override
                long value(Microtime value) {
                    return value.micros();
                }

                @Override
                Microtime of(long value) {
                    return new Microtime(value);
                }
            };

    /** The codec of a {@code millitime}. */
    public static final Codec<Millitime> MILLITIME =
            new TimeCodec<>() {
                @Override
                long value(Millitime value) {
                    return value.millis();
                }

                @Override
                Millitime of(long value) {
                    return new Millitime(value);
                }
            };

    /** The codec of a {@code duration}. */
    public static final Codec<Duration> DURATION =
            new TimeCodec<>() {
                @Override
                long value(Duration value) {
                    return value.nanos();
                }

                @Override
                Duration of(long value) {
                    return new Duration(value);
                }
            };

    /**
     * The codec of a type whose values are all one size.
     *
     * @param <T> the type
     */
    abstract static class Fixed<T> implements Codec<T> {

        /** The size. */
        private final int size;

        /**
         * Creates a new codec of a fixed-size type.
         *
         * @param size the size
         */
        Fixed(int size) {
            this.size = size;
        }

        @Override
        public final int size() {
            return this.size;
        }

        @Override
        public final T decode(byte[] bytes, int start, int end, int levels) throws DecodeException {
            Read.checkSize(start, end, this.size);
            return read(bytes, start);
        }

        /**
         * Reads a value, whose bytes are there.
         *
         * @param bytes the bytes
         * @param offset the offset
         * @return the value
         * @throws DecodeException if the bytes are not a value
         */
        abstract T read(byte[] bytes, int offset) throws DecodeException;
    }

    /**
     * The codec of a time type, of an {@code i64}.
     *
     * @param <T> the type
     */
    abstract static class TimeCodec<T extends Comparable<T>> extends Fixed<T> {

        /** Creates a new codec of a time type. */
        TimeCodec() {
            super(8);
        }

        /**
         * Gets the {@code i64} of a time.
         *
         * @param value the time
         * @return the {@code i64}
         */
        abstract long value(T value);

        /**
         * Creates the time of an {@code i64}.
         *
         * @param value the {@code i64}
         * @return the time
         */
        abstract T of(long value);

        @Override
        public void encode(T value, Writer writer) {
            writer.writeLong(value(value));
        }

        @Override
        T read(byte[] bytes, int offset) {
            return of(Read.u64(bytes, offset));
        }

        @Override
        public int compare(T a, T b) {
            return a.compareTo(b);
        }

        @Override
        public void writeJson(T value, JsonWriter writer) {
            writer.value(Long.toString(value(value)));
        }

        @Override
        public T readJson(JsonReader reader) throws JsonException {
            return of(Json.readI64(reader));
        }

        @Override
        public boolean isTextKey() {
            return true;
        }

        @Override
        public String toKey(T value) {
            return Long.toString(value(value));
        }

        @Override
        public T fromKey(String key, JsonReader reader) throws JsonException {
            return of(Json.keyI64(reader, key));
        }
    }
}
