package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.Packet;
import io.github.protopacket.Source;
import io.github.protopacket.Writer;
import io.github.protopacket.types.ByteList;

import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;

/**
 * The functions that read the checked bytes of a ref, and the viewers of its values.
 *
 * <p>A list, a set and a map are views of the bytes, which read an element when it is used. A set
 * and a map find a value or a key by its order.
 */
public final class Views {

    /** The viewer of a {@code string}, which decodes it when it is used. */
    public static final Viewer<String> STRING = Views::string;

    /** The viewer of a list or an array of bytes, which views them without copying them. */
    public static final Viewer<ByteList> BYTES = ByteList::wrap;

    private Views() {}

    //
    // Values
    //

    /**
     * Reads a {@code bool}, whose byte is 0 or 1.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the value
     */
    public static boolean bool(byte[] bytes, int offset) {
        return bytes[offset] != 0;
    }

    /**
     * Reads an {@code f32}.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the value
     */
    public static float f32(byte[] bytes, int offset) {
        return Float.intBitsToFloat(Read.u32(bytes, offset));
    }

    /**
     * Reads an {@code f64}.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the value
     */
    public static double f64(byte[] bytes, int offset) {
        return Double.longBitsToDouble(Read.u64(bytes, offset));
    }

    /**
     * Reads the tag number of an enum.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the tag number
     */
    public static int enumTag(byte[] bytes, int offset) {
        return Short.toUnsignedInt(Read.u16(bytes, offset));
    }

    /**
     * Decodes a {@code string}, whose bytes are valid UTF-8.
     *
     * @param bytes the bytes
     * @param start the start
     * @param end the end
     * @return the value
     */
    public static String string(byte[] bytes, int start, int end) {
        return new String(bytes, start, end - start, StandardCharsets.UTF_8);
    }

    /**
     * Decodes a value, whose bytes are checked.
     *
     * @param codec the codec
     * @param bytes the bytes
     * @param start the start of the value
     * @param end the end of the value
     * @param <T> the type
     * @return the value
     * @throws IllegalStateException if the bytes are not a value, which a checked ref never has
     */
    public static <T> T decode(Codec<T> codec, byte[] bytes, int start, int end) {
        try {
            return codec.decode(bytes, start, end, Packet.MAX_NESTED_LEVELS);
        } catch (DecodeException error) {
            throw invalid(error);
        }
    }

    /**
     * Encodes any form of a value, then decodes it.
     *
     * @param source the form of the value
     * @param codec the codec
     * @param <T> the type
     * @return the value
     */
    public static <T> T decode(Source<T> source, Codec<T> codec) {
        Writer writer = new Writer();
        source.encodeTo(writer);
        byte[] bytes = writer.toByteArray();
        return decode(codec, bytes, 0, bytes.length);
    }

    /**
     * Gets the error of bytes that were checked, but are not a value.
     *
     * @param error the error of the decoder
     * @return the error
     */
    static IllegalStateException invalid(DecodeException error) {
        return new IllegalStateException("the checked bytes are not valid", error);
    }

    //
    // Viewers
    //

    /**
     * Creates the viewer that decodes a value when it is used.
     *
     * @param codec the codec
     * @param <T> the type
     * @return the viewer
     */
    public static <T> Viewer<T> decoded(Codec<T> codec) {
        return (bytes, start, end) -> decode(codec, bytes, start, end);
    }

    /**
     * Creates the viewer of a list.
     *
     * @param codec the codec of an element
     * @param element the viewer of an element
     * @param <T> the type of an element
     * @param <V> the type of the view of an element
     * @return the viewer
     */
    public static <T, V> Viewer<List<V>> list(Codec<T> codec, Viewer<V> element) {
        return (bytes, start, end) -> ListView.list(bytes, start, end, codec, element);
    }

    /**
     * Creates the viewer of an array.
     *
     * @param codec the codec of an element
     * @param element the viewer of an element
     * @param length the length
     * @param <T> the type of an element
     * @param <V> the type of the view of an element
     * @return the viewer
     */
    public static <T, V> Viewer<List<V>> array(Codec<T> codec, Viewer<V> element, int length) {
        return (bytes, start, end) -> ListView.array(bytes, start, end, codec, element, length);
    }

    /**
     * Creates the viewer of a set, whose {@link Set#contains} takes any form of an element.
     *
     * @param codec the codec of an element
     * @param element the viewer of an element
     * @param <T> the type of an element
     * @param <V> the type of the view of an element
     * @return the viewer
     */
    public static <T, V> Viewer<Set<V>> set(Codec<T> codec, Viewer<V> element) {
        return (bytes, start, end) ->
                new SetView<>(ListView.list(bytes, start, end, codec, element));
    }

    /**
     * Creates the viewer of a map, whose {@link Map#get} takes any form of a key.
     *
     * @param key the codec of a key
     * @param keyViewer the viewer of a key
     * @param value the codec of a value
     * @param valueViewer the viewer of a value
     * @param <K> the type of a key
     * @param <KV> the type of the view of a key
     * @param <T> the type of a value
     * @param <VV> the type of the view of a value
     * @return the viewer
     */
    public static <K, KV, T, VV> Viewer<Map<KV, VV>> map(
            Codec<K> key, Viewer<KV> keyViewer, Codec<T> value, Viewer<VV> valueViewer) {
        return (bytes, start, end) ->
                MapView.of(bytes, start, end, key, keyViewer, value, valueViewer);
    }

    /**
     * Creates the viewer of an optional value, which isn't a struct field.
     *
     * @param base the codec of a value
     * @param viewer the viewer of a value
     * @param <T> the type of a value
     * @param <V> the type of the view of a value
     * @return the viewer
     */
    public static <T, V> Viewer<Optional<V>> option(Codec<T> base, Viewer<V> viewer) {
        return (bytes, start, end) ->
                switch (base.absence()) {
                    case PRESENCE_BYTE ->
                            bytes[start] == 1
                                    ? Optional.of(viewer.view(bytes, start + 1, end))
                                    : Optional.empty();
                    case ZERO_TAG ->
                            Read.u16(bytes, start) != 0
                                    ? Optional.of(viewer.view(bytes, start, end))
                                    : Optional.empty();
                    case EMPTY ->
                            start != end
                                    ? Optional.of(viewer.view(bytes, start, end))
                                    : Optional.empty();
                };
    }
}
