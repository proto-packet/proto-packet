package io.github.protopacket.bench;

import io.github.protopacket.Writer;
import io.github.protopacket.bench.cases.Case;
import io.github.protopacket.bench.cases.CaseName;

import org.openjdk.jmh.annotations.Benchmark;
import org.openjdk.jmh.annotations.BenchmarkMode;
import org.openjdk.jmh.annotations.Fork;
import org.openjdk.jmh.annotations.Measurement;
import org.openjdk.jmh.annotations.Mode;
import org.openjdk.jmh.annotations.OutputTimeUnit;
import org.openjdk.jmh.annotations.Param;
import org.openjdk.jmh.annotations.Scope;
import org.openjdk.jmh.annotations.Setup;
import org.openjdk.jmh.annotations.State;
import org.openjdk.jmh.annotations.Warmup;

import java.util.concurrent.TimeUnit;

/**
 * Times each measurement of each case.
 *
 * <p>Each time is for one whole value of the dataset. (ex: the whole log) A case is checked before
 * it is timed, so a measurement that reads a wrong value can't post a fast time.
 */
@State(Scope.Benchmark)
@BenchmarkMode(Mode.AverageTime)
@OutputTimeUnit(TimeUnit.NANOSECONDS)
@Fork(1)
@Warmup(iterations = 5, time = 1)
@Measurement(iterations = 5, time = 1)
public class Benchmarks {

    /** The name of the case that is timed. */
    @Param public CaseName name;

    /** The case that is timed. */
    private Case<?, ?, ?> timed;

    /** Creates the benchmarks. */
    public Benchmarks() {}

    /** Creates the case and checks it. */
    @Setup
    public void setup() {
        this.timed = this.name.create();
    }

    /**
     * Encodes the value, which is already built, to a new array.
     *
     * @return the bytes
     */
    @Benchmark
    public byte[] encode() {
        return this.timed.encode();
    }

    /**
     * Encodes the value, which is already built, to a writer that is reused.
     *
     * @return the writer
     */
    @Benchmark
    public Writer encodeTo() {
        return this.timed.encodeTo();
    }

    /**
     * Decodes the bytes, which aren't trusted, to a value.
     *
     * @return the value
     */
    @Benchmark
    public Object decode() {
        return this.timed.decode();
    }

    /**
     * Validates the bytes, without reading the values.
     *
     * @return the ref
     */
    @Benchmark
    public Object validate() {
        return this.timed.validate();
    }

    /**
     * Validates the bytes, and then reads every field of a ref into a checksum.
     *
     * @return the checksum
     */
    @Benchmark
    public long readAll() {
        return this.timed.readAll();
    }

    /**
     * Reads every field of a ref into a checksum, with no validation.
     *
     * @return the checksum
     */
    @Benchmark
    public long readAllTrusted() {
        return this.timed.readAllTrusted();
    }

    /**
     * Reads one field of a late element of a ref, with no validation.
     *
     * @return the value of the field
     */
    @Benchmark
    public long readOne() {
        return this.timed.readOne();
    }

    /**
     * Builds the value from the data of the program, and encodes it to a writer that is reused.
     *
     * @return the writer
     */
    @Benchmark
    public Writer buildNative() {
        return this.timed.buildNative();
    }

    /**
     * Encodes the data of the program with the generated builder, to a writer that is reused.
     *
     * @return the writer
     */
    @Benchmark
    public Writer build() {
        return this.timed.build();
    }

    /**
     * Writes the JSON text of the value.
     *
     * @return the text
     */
    @Benchmark
    public String toJson() {
        return this.timed.toJson();
    }

    /**
     * Reads a value from the JSON text.
     *
     * @return the value
     */
    @Benchmark
    public Object fromJson() {
        return this.timed.fromJson();
    }
}
