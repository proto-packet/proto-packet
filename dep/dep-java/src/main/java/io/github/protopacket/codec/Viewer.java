package io.github.protopacket.codec;

/**
 * Views the bytes of a value that are already checked, without copying them.
 *
 * <p>A ref gives the values of its fields with viewers, which read the bytes when they are used.
 *
 * @param <V> the type of a view
 */
@FunctionalInterface
public interface Viewer<V> {

    /**
     * Views the bytes of a value, which are checked.
     *
     * @param bytes the bytes
     * @param start the start of the value
     * @param end the end of the value
     * @return the view
     */
    V view(byte[] bytes, int start, int end);
}
