package io.github.protopacket;

import java.util.AbstractCollection;
import java.util.AbstractList;
import java.util.AbstractMap;
import java.util.AbstractSet;
import java.util.Collection;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.RandomAccess;
import java.util.Set;
import java.util.function.Function;

/**
 * The views of the collections of a program, with each element mapped by a function when it is
 * used.
 *
 * <p>A builder takes them in place of a list, a set or a map, so it encodes the values of the
 * program without copying them first. (ex: {@code Mapped.list(users, UserBuilder::of)})
 */
public final class Mapped {

    private Mapped() {}

    /**
     * Views the {@code values} as a list of their mapped values.
     *
     * @param values the values
     * @param function the function that maps a value
     * @param <P> the type of a value
     * @param <E> the type of a mapped value
     * @return the view
     */
    public static <P, E> List<E> list(List<P> values, Function<? super P, ? extends E> function) {
        Objects.requireNonNull(values);
        Objects.requireNonNull(function);
        class MappedList extends AbstractList<E> implements RandomAccess {
            @Override
            public E get(int index) {
                return function.apply(values.get(index));
            }

            @Override
            public int size() {
                return values.size();
            }
        }
        return new MappedList();
    }

    /**
     * Views the {@code values} as a collection of their mapped values, which a set takes.
     *
     * @param values the values
     * @param function the function that maps a value
     * @param <P> the type of a value
     * @param <E> the type of a mapped value
     * @return the view
     */
    public static <P, E> Collection<E> collection(
            Collection<P> values, Function<? super P, ? extends E> function) {
        Objects.requireNonNull(values);
        Objects.requireNonNull(function);
        return new AbstractCollection<>() {
            @Override
            public Iterator<E> iterator() {
                return mapped(values.iterator(), function);
            }

            @Override
            public int size() {
                return values.size();
            }
        };
    }

    /**
     * Views the {@code map} as a map of the same keys to their mapped values.
     *
     * @param map the map
     * @param function the function that maps a value
     * @param <K> the type of a key
     * @param <P> the type of a value
     * @param <V> the type of a mapped value
     * @return the view
     */
    public static <K, P, V> Map<K, V> values(
            Map<K, P> map, Function<? super P, ? extends V> function) {
        Objects.requireNonNull(map);
        Objects.requireNonNull(function);
        return new AbstractMap<>() {
            @Override
            public Set<Map.Entry<K, V>> entrySet() {
                return new AbstractSet<>() {
                    @Override
                    public Iterator<Map.Entry<K, V>> iterator() {
                        return mapped(
                                map.entrySet().iterator(),
                                entry ->
                                        new AbstractMap.SimpleImmutableEntry<>(
                                                entry.getKey(), function.apply(entry.getValue())));
                    }

                    @Override
                    public int size() {
                        return map.size();
                    }
                };
            }

            @Override
            public int size() {
                return map.size();
            }
        };
    }

    /**
     * Maps each value of the {@code iterator} when it is used.
     *
     * @param iterator the iterator
     * @param function the function that maps a value
     * @param <P> the type of a value
     * @param <E> the type of a mapped value
     * @return the iterator of the mapped values
     */
    private static <P, E> Iterator<E> mapped(
            Iterator<P> iterator, Function<? super P, ? extends E> function) {
        return new Iterator<>() {
            @Override
            public boolean hasNext() {
                return iterator.hasNext();
            }

            @Override
            public E next() {
                return function.apply(iterator.next());
            }
        };
    }
}
