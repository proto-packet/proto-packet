package io.github.protopacket.bench.model;

/** The data of a dataset, as the plain values of a program that every form is built from. */
public interface Dataset {

    /**
     * Folds every value of the dataset into a checksum.
     *
     * @return the checksum
     */
    long checksum();

    /**
     * Gets the value that the {@code readOne} measurement reads.
     *
     * @return the value
     */
    long readOne();
}
