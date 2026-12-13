package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.Packet;
import io.github.protopacket.Writer;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;
import io.github.protopacket.json.JsonWriter;

/** The codecs of the generated structs, messages and variants. */
public final class Named {

    private Named() {}

    /**
     * The static {@code decode} function of a generated type.
     *
     * @param <T> the type
     */
    @FunctionalInterface
    public interface Decoder<T> {

        /**
         * Decodes a value.
         *
         * @param bytes the bytes
         * @param start the start of the value
         * @param end the end of the value
         * @param levels the levels left for the value
         * @return the value
         * @throws DecodeException if the bytes are not an encoding of a value
         */
        T decode(byte[] bytes, int start, int end, int levels) throws DecodeException;
    }

    /**
     * The static {@code validate} function of the ref of a generated type.
     */
    @FunctionalInterface
    public interface Validator {

        /**
         * Checks the bytes are an encoding of a value, without decoding it.
         *
         * @param bytes the bytes
         * @param start the start of the value
         * @param end the end of the value
         * @param levels the levels left for the value
         * @throws DecodeException if the bytes are not an encoding of a value
         */
        void validate(byte[] bytes, int start, int end, int levels) throws DecodeException;
    }

    /**
     * The static {@code readJson} function of a generated type.
     *
     * @param <T> the type
     */
    @FunctionalInterface
    public interface JsonDecoder<T> {

        /**
         * Reads the JSON of a value.
         *
         * @param reader the reader
         * @return the value
         * @throws JsonException if the JSON is not a value
         */
        T readJson(JsonReader reader) throws JsonException;
    }

    /**
     * Checks the tag number of a case a variant doesn't know.
     *
     * @param tagNumber the tag number
     * @param known the tag numbers of the cases the variant knows
     * @throws IllegalArgumentException if the tag number is not from 1 to 65535, or is known
     */
    public static void checkUnrecognized(int tagNumber, int... known) {
        if (tagNumber < 1 || tagNumber > 0xFFFF) {
            throw new IllegalArgumentException("not a tag number: " + tagNumber);
        }
        for (int tag : known) {
            if (tag == tagNumber) {
                throw new IllegalArgumentException("a known tag number: " + tagNumber);
            }
        }
    }

    /**
     * Creates the codec of a struct.
     *
     * @param <T> the struct
     * @param size the size of the struct, or {@link Codec#VARIABLE}
     * @param decoder the decode function
     * @param validator the validate function
     * @param jsonDecoder the JSON read function
     * @return the codec
     */
    public static <T extends Packet & Comparable<T>> Codec<T> struct(
            int size, Decoder<T> decoder, Validator validator, JsonDecoder<T> jsonDecoder) {
        return new PacketCodec<>(
                size, Codec.Absence.PRESENCE_BYTE, false, decoder, validator, jsonDecoder);
    }

    /**
     * Creates the codec of a message.
     *
     * @param <T> the message
     * @param decoder the decode function
     * @param validator the validate function
     * @param jsonDecoder the JSON read function
     * @return the codec
     */
    public static <T extends Packet & Comparable<T>> Codec<T> message(
            Decoder<T> decoder, Validator validator, JsonDecoder<T> jsonDecoder) {
        return new PacketCodec<>(
                Codec.VARIABLE, Codec.Absence.PRESENCE_BYTE, true, decoder, validator, jsonDecoder);
    }

    /**
     * Creates the codec of a variant.
     *
     * @param <T> the variant
     * @param decoder the decode function
     * @param validator the validate function
     * @param jsonDecoder the JSON read function
     * @return the codec
     */
    public static <T extends Packet & Comparable<T>> Codec<T> variant(
            Decoder<T> decoder, Validator validator, JsonDecoder<T> jsonDecoder) {
        return new PacketCodec<>(
                Codec.VARIABLE, Codec.Absence.EMPTY, true, decoder, validator, jsonDecoder);
    }

    /**
     * The codec of a struct, a message or a variant, by its own functions.
     *
     * <p>A message and a variant is ordered by its bytes, so its order compares its encodings.
     *
     * @param <T> the type
     */
    private static final class PacketCodec<T extends Packet & Comparable<T>> implements Codec<T> {

        private final int size;
        private final Absence absence;
        private final boolean isByteOrder;
        private final Decoder<T> decoder;
        private final Validator validator;
        private final JsonDecoder<T> jsonDecoder;

        PacketCodec(
                int size,
                Absence absence,
                boolean isByteOrder,
                Decoder<T> decoder,
                Validator validator,
                JsonDecoder<T> jsonDecoder) {
            this.size = size;
            this.absence = absence;
            this.isByteOrder = isByteOrder;
            this.decoder = decoder;
            this.validator = validator;
            this.jsonDecoder = jsonDecoder;
        }

        @Override
        public int size() {
            return this.size;
        }

        @Override
        public Absence absence() {
            return this.absence;
        }

        @Override
        public void encode(T value, Writer writer) {
            value.encodeTo(writer);
        }

        @Override
        public T decode(byte[] bytes, int start, int end, int levels) throws DecodeException {
            return this.decoder.decode(bytes, start, end, levels);
        }

        @Override
        public void validate(byte[] bytes, int start, int end, int levels) throws DecodeException {
            this.validator.validate(bytes, start, end, levels);
        }

        @Override
        public int compare(T a, T b) {
            return a.compareTo(b);
        }

        @Override
        public int compareEncoded(T a, T b) {
            return this.isByteOrder ? a.compareTo(b) : Codec.super.compareEncoded(a, b);
        }

        @Override
        public void writeJson(T value, JsonWriter writer) {
            value.writeJson(writer);
        }

        @Override
        public T readJson(JsonReader reader) throws JsonException {
            return this.jsonDecoder.readJson(reader);
        }
    }
}
