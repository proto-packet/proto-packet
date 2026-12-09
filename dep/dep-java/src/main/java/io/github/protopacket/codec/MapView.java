package io.github.protopacket.codec;

import io.github.protopacket.Packet;
import io.github.protopacket.Source;

import java.util.AbstractMap;
import java.util.AbstractSet;
import java.util.Iterator;
import java.util.Map;
import java.util.NoSuchElementException;
import java.util.Set;

/**
 * A view of the checked bytes of a map, which finds a key by its order.
 *
 * @param <K> the type of a key
 * @param <KV> the type of the view of a key
 * @param <T> the type of a value
 * @param <VV> the type of the view of a value
 */
final class MapView<K, KV, T, VV> extends AbstractMap<KV, VV> {

    /** The keys, in order. */
    private final ListView<K, KV> keys;

    /** The values, in the order of their keys. */
    private final ListView<T, VV> values;

    /**
     * Creates a view of the entries.
     *
     * @param keys the keys, in order
     * @param values the values, in the order of their keys
     */
    private MapView(ListView<K, KV> keys, ListView<T, VV> values) {
        this.keys = keys;
        this.values = values;
    }

    /**
     * Views a map.
     *
     * @param bytes the bytes
     * @param start the start
     * @param end the end
     * @param key the codec of a key
     * @param keyViewer the viewer of a key
     * @param value the codec of a value
     * @param valueViewer the viewer of a value
     * @param <K> the type of a key
     * @param <KV> the type of the view of a key
     * @param <T> the type of a value
     * @param <VV> the type of the view of a value
     * @return the view
     */
    static <K, KV, T, VV> MapView<K, KV, T, VV> of(
            byte[] bytes,
            int start,
            int end,
            Codec<K> key,
            Viewer<KV> keyViewer,
            Codec<T> value,
            Viewer<VV> valueViewer) {
        if (start == end) {
            return new MapView<>(
                    ListView.list(bytes, start, end, key, keyViewer),
                    ListView.array(bytes, start, end, value, valueViewer, 0));
        }
        int values = start + Read.u32(bytes, start);
        ListView<K, KV> keys = ListView.list(bytes, start + 4, values, key, keyViewer);
        return new MapView<>(
                keys, ListView.array(bytes, values, end, value, valueViewer, keys.size()));
    }

    /**
     * Finds an element of a list in order, which is any form of the element.
     *
     * @param elements the elements, in order
     * @param value the element
     * @param <T> the type of an element
     * @return the index, or -1 if the list doesn't have it
     */
    @SuppressWarnings("unchecked")
    static <T> int find(ListView<T, ?> elements, Object value) {
        if (value == null) {
            return -1;
        }
        Codec<T> codec = elements.codec();
        try {
            T key =
                    value instanceof Source<?> source && !(value instanceof Packet)
                            ? Views.decode((Source<T>) source, codec)
                            : (T) value;
            int low = 0;
            int high = elements.size() - 1;
            while (low <= high) {
                int middle = (low + high) >>> 1;
                int order = codec.compare(elements.decode(middle), key);
                if (order < 0) {
                    low = middle + 1;
                } else if (order > 0) {
                    high = middle - 1;
                } else {
                    return middle;
                }
            }
            return -1;
        } catch (ClassCastException error) {
            return -1;
        }
    }

    @Override
    public int size() {
        return this.keys.size();
    }

    /**
     * Gets the value of a key, which is any form of the key.
     *
     * @param key the key
     * @return the value, or {@code null} if the map doesn't have the key
     */
    @Override
    public VV get(Object key) {
        int index = find(this.keys, key);
        return index < 0 ? null : this.values.get(index);
    }

    /**
     * Checks if the map has a key, which is any form of the key.
     *
     * @param key the key
     * @return whether the map has it
     */
    @Override
    public boolean containsKey(Object key) {
        return find(this.keys, key) >= 0;
    }

    @Override
    public Set<Map.Entry<KV, VV>> entrySet() {
        return new AbstractSet<>() {
            @Override
            public int size() {
                return MapView.this.size();
            }

            @Override
            public Iterator<Map.Entry<KV, VV>> iterator() {
                return new Iterator<>() {
                    private int index;

                    @Override
                    public boolean hasNext() {
                        return this.index < size();
                    }

                    @Override
                    public Map.Entry<KV, VV> next() {
                        if (!hasNext()) {
                            throw new NoSuchElementException();
                        }
                        int at = this.index++;
                        return new AbstractMap.SimpleImmutableEntry<>(
                                MapView.this.keys.get(at), MapView.this.values.get(at));
                    }
                };
            }
        };
    }
}
