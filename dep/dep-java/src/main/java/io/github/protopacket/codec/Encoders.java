package io.github.protopacket.codec;

import io.github.protopacket.Source;
import io.github.protopacket.Writer;

import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.Optional;

/**
 * The encoders of the values the builders and the bufs take, which are any forms of the values of
 * the generated types they hold.
 *
 * <p>A set and the keys of a map are in any order, and are sorted like a setter of a generated type
 * sorts them if they are not in the order of their type.
 */
public final class Encoders {

    private Encoders() {}

    /**
     * Creates the encoder of any form of a value of a generated type.
     *
     * @param codec the codec of the type
     * @param <T> the type
     * @return the encoder
     */
    public static <T> Encoder<Source<T>> source(Codec<T> codec) {
        return new Encoder<>() {
            @Override
            public int size() {
                return codec.size();
            }

            @Override
            public Absence absence() {
                return codec.absence();
            }

            @Override
            public void encode(Source<T> value, Writer writer) {
                value.encodeTo(writer);
            }
        };
    }

    /**
     * Creates the encoder of a list.
     *
     * @param element the encoder of an element
     * @param <E> the type of an element
     * @return the encoder
     */
    public static <E> Encoder<List<? extends E>> list(Encoder<E> element) {
        return new Encoder<>() {
            @Override
            public int size() {
                return VARIABLE;
            }

            @Override
            public void encode(List<? extends E> value, Writer writer) {
                Elements.encodeList(value, element, writer);
            }
        };
    }

    /**
     * Creates the encoder of an array.
     *
     * @param element the encoder of an element
     * @param length the length
     * @param <E> the type of an element
     * @return the encoder
     */
    public static <E> Encoder<List<? extends E>> array(Encoder<E> element, int length) {
        return new Encoder<>() {
            @Override
            public int size() {
                if (element.size() < 0) {
                    return VARIABLE;
                }
                if (element.isBit()) {
                    return (length + 7) >>> 3;
                }
                return Math.multiplyExact(length, element.size());
            }

            @Override
            public void encode(List<? extends E> value, Writer writer) {
                Containers.checkLength(value.size(), length);
                Elements.encodeArray(value, element, writer);
            }
        };
    }

    /**
     * Creates the encoder of a set.
     *
     * @param element the codec of an element
     * @param <T> the type of an element
     * @return the encoder
     */
    public static <T> Encoder<Collection<? extends T>> set(Codec<T> element) {
        return new Encoder<>() {
            @Override
            public int size() {
                return VARIABLE;
            }

            @Override
            public void encode(Collection<? extends T> value, Writer writer) {
                if (Containers.isInOrder(value, element)) {
                    Elements.encodeList(value, element, writer);
                } else {
                    Elements.encodeList(Containers.copySet(value, element), element, writer);
                }
            }
        };
    }

    /**
     * Creates the encoder of a map.
     *
     * @param key the codec of a key
     * @param value the encoder of a value
     * @param <K> the type of a key
     * @param <V> the type of a value
     * @return the encoder
     */
    public static <K, V> Encoder<Map<? extends K, ? extends V>> map(
            Codec<K> key, Encoder<V> value) {
        return new Encoder<>() {
            @Override
            public int size() {
                return VARIABLE;
            }

            @Override
            public void encode(Map<? extends K, ? extends V> map, Writer writer) {
                if (Containers.isInOrder(map.keySet(), key)) {
                    Containers.encodeMap(map, key, value, writer);
                } else {
                    Containers.encodeMap(Containers.copyMap(map, key), key, value, writer);
                }
            }
        };
    }

    /**
     * Creates the encoder of an optional value, which isn't a struct field.
     *
     * @param base the encoder of a value
     * @param <T> the type of a value
     * @return the encoder
     */
    public static <T> Encoder<Optional<? extends T>> option(Encoder<T> base) {
        return new Encoder<>() {
            @Override
            public int size() {
                int size = base.size();
                return switch (base.absence()) {
                    case PRESENCE_BYTE -> size < 0 ? VARIABLE : size + 1;
                    case ZERO_TAG, EMPTY -> size;
                };
            }

            @Override
            public void encode(Optional<? extends T> value, Writer writer) {
                Containers.encodeOption(value, base, writer);
            }
        };
    }
}
