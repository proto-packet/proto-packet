package io.github.protopacket.bench.cases;

import io.github.protopacket.DecodeException;
import io.github.protopacket.Packet;
import io.github.protopacket.Source;
import io.github.protopacket.Writer;
import io.github.protopacket.bench.model.Dataset;
import io.github.protopacket.codec.Codec;
import io.github.protopacket.codec.Viewer;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;

import java.util.Arrays;

/**
 * A dataset in a flavour of the schema, with each thing that is timed on it.
 *
 * <p>Each function works on one whole value of the dataset. (ex: the whole log)
 *
 * @param <D> the type of the data
 * @param <T> the generated type of the value
 * @param <R> the ref of the generated type
 */
public abstract class Case<D extends Dataset, T extends Packet & Source<T>, R> {

    /** The data of the dataset. */
    private final D data;

    /** The codec of the value. */
    private final Codec<T> codec;

    /** The viewer of the refs of the value. */
    private final Viewer<R> viewer;

    /** The value. */
    private final T value;

    /** The encoded bytes of the value. */
    private final byte[] bytes;

    /** The JSON text of the value. */
    private final String json;

    /** The writer that is reused. */
    private final Writer writer = new Writer();

    /**
     * Creates the case of the data.
     *
     * @param data the data
     * @param value the value of the data
     * @param codec the codec of the value
     * @param viewer the viewer of the refs of the value
     */
    Case(D data, T value, Codec<T> codec, Viewer<R> viewer) {
        this.data = data;
        this.codec = codec;
        this.viewer = viewer;
        this.value = value;
        this.bytes = value.encode();
        this.json = value.toJson();
    }

    /**
     * Gets the number of encoded bytes.
     *
     * @return the number of bytes
     */
    public final int size() {
        return this.bytes.length;
    }

    /**
     * Gets the number of chars of the JSON text, which are all ASCII.
     *
     * @return the number of chars
     */
    public final int jsonSize() {
        return this.json.length();
    }

    /**
     * Encodes the value, which is already built, to a new array.
     *
     * @return the bytes
     */
    public final byte[] encode() {
        return this.value.encode();
    }

    /**
     * Encodes the value, which is already built, to the writer that is reused.
     *
     * @return the writer
     */
    public final Writer encodeTo() {
        return write(this.value);
    }

    /**
     * Decodes the bytes to a value.
     *
     * @return the value
     */
    public final T decode() {
        try {
            return this.codec.decode(this.bytes, 0, this.bytes.length, Packet.MAX_NESTED_LEVELS);
        } catch (DecodeException exception) {
            throw new IllegalStateException(exception);
        }
    }

    /**
     * Validates the bytes, without reading the values.
     *
     * @return the ref of the bytes
     */
    public final R validate() {
        try {
            this.codec.validate(this.bytes, 0, this.bytes.length, Packet.MAX_NESTED_LEVELS);
        } catch (DecodeException exception) {
            throw new IllegalStateException(exception);
        }
        return trusted();
    }

    /**
     * Validates the bytes, and then reads every field of a ref into a checksum.
     *
     * @return the checksum
     */
    public final long readAll() {
        return sum(validate());
    }

    /**
     * Reads every field of a ref into a checksum, with no validation.
     *
     * @return the checksum
     */
    public final long readAllTrusted() {
        return sum(trusted());
    }

    /**
     * Reads one field of a late element of a ref, with no validation.
     *
     * @return the value of the field
     */
    public final long readOne() {
        return one(trusted());
    }

    /**
     * Builds the value from the data of the program, and encodes it to the writer.
     *
     * @return the writer
     */
    public final Writer buildNative() {
        return write(toNative(this.data));
    }

    /**
     * Encodes the data of the program to the writer with the generated builder.
     *
     * @return the writer
     */
    public final Writer build() {
        return write(toBuilder(this.data));
    }

    /**
     * Writes the JSON text of the value.
     *
     * @return the text
     */
    public final String toJson() {
        return this.value.toJson();
    }

    /**
     * Reads a value from the JSON text.
     *
     * @return the value
     */
    public final T fromJson() {
        try {
            return this.codec.readJson(new JsonReader(this.json));
        } catch (JsonException exception) {
            throw new IllegalStateException(exception);
        }
    }

    /**
     * Checks that each function gives the values of the data, so a broken one can't post a fast
     * time.
     */
    public final void check() {
        long checksum = this.data.checksum();
        check("encode", Arrays.equals(encode(), this.bytes));
        check("encodeTo", Arrays.equals(encodeTo().toByteArray(), this.bytes));
        check("decode", decode().equals(this.value));
        check("readAll", readAll() == checksum);
        check("readAllTrusted", readAllTrusted() == checksum);
        check("readOne", readOne() == this.data.readOne());
        check("buildNative", Arrays.equals(buildNative().toByteArray(), this.bytes));
        check("build", Arrays.equals(build().toByteArray(), this.bytes));
        check("toJson", toJson().equals(this.json));
        check("fromJson", fromJson().equals(this.value));
    }

    /**
     * Creates the value of the data.
     *
     * @param data the data
     * @return the value
     */
    abstract T toNative(D data);

    /**
     * Creates the generated builder of the data.
     *
     * @param data the data
     * @return the builder
     */
    abstract Source<T> toBuilder(D data);

    /**
     * Reads every field of the ref into a checksum, in the order of {@link Dataset#checksum()}.
     *
     * @param ref the ref
     * @return the checksum
     */
    abstract long sum(R ref);

    /**
     * Reads the value of {@link Dataset#readOne()} from the ref.
     *
     * @param ref the ref
     * @return the value
     */
    abstract long one(R ref);

    /**
     * Gets a ref of the bytes, with no validation.
     *
     * @return the ref
     */
    private R trusted() {
        return this.viewer.view(this.bytes, 0, this.bytes.length);
    }

    /**
     * Encodes the source to the writer that is reused.
     *
     * @param source the value or the builder
     * @return the writer
     */
    private Writer write(Source<?> source) {
        this.writer.clear();
        source.encodeTo(this.writer);
        return this.writer;
    }

    /**
     * Checks a measurement.
     *
     * @param measurement the name of the measurement
     * @param isRight whether it gives the right value
     */
    private void check(String measurement, boolean isRight) {
        if (!isRight) {
            throw new IllegalStateException(
                    getClass().getSimpleName() + "." + measurement + " gives a wrong value");
        }
    }
}
