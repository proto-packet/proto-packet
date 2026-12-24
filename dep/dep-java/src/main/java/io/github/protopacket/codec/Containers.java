package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.DecodeException.Reason;
import io.github.protopacket.EncodeException;
import io.github.protopacket.Writer;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;
import io.github.protopacket.json.JsonWriter;

import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Optional;
import java.util.SortedMap;
import java.util.SortedSet;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.function.UnaryOperator;

/**
 * The codecs of lists, arrays, sets, maps and optional values, of the elements of any type.
 *
 * <p>The values are immutable. A list or an array is a {@code List}, a set a {@code SortedSet} and
 * a map a {@code SortedMap}, in the order of its elements or its keys.
 */
public final class Containers {

    private Containers() {}

    //
    // Lists
    //

    /**
     * Creates the codec of a list.
     *
     * @param element the codec of an element
     * @param <T> the type of an element
     * @return the codec
     */
    public static <T> Codec<List<T>> list(Codec<T> element) {
        return new ListCodec<>(element, -1);
    }

    /**
     * Creates the codec of an array.
     *
     * @param element the codec of an element
     * @param length the length
     * @param <T> the type of an element
     * @return the codec
     */
    public static <T> Codec<List<T>> array(Codec<T> element, int length) {
        return new ListCodec<>(element, length);
    }

    /**
     * Copies the values to an immutable list.
     *
     * @param values the values, none of which is {@code null}
     * @param <T> the type of a value
     * @return the list
     */
    public static <T> List<T> copyList(Collection<? extends T> values) {
        return List.copyOf(values);
    }

    /**
     * Copies the values to an immutable list, checking each element.
     *
     * @param values the values, none of which is {@code null}
     * @param check the check applied to each element
     * @param <T> the type of a value
     * @return the list
     */
    public static <T> List<T> copyList(Collection<? extends T> values, UnaryOperator<T> check) {
        List<T> copy = new ArrayList<>(values.size());
        for (T value : values) {
            copy.add(check.apply(Objects.requireNonNull(value)));
        }
        return Collections.unmodifiableList(copy);
    }

    /**
     * Creates a checker for a list.
     *
     * @param check the check applied to each element
     * @param <T> the type of an element
     * @return the checker
     */
    public static <T> UnaryOperator<List<T>> listChecker(UnaryOperator<T> check) {
        return values -> copyList(values, check);
    }

    /**
     * Copies the values to an immutable array.
     *
     * @param values the values, none of which is {@code null}
     * @param length the length of the array
     * @param <T> the type of a value
     * @return the array
     * @throws IllegalArgumentException if there are more or fewer values than the length
     */
    public static <T> List<T> copyArray(Collection<? extends T> values, int length) {
        checkLength(values.size(), length);
        return List.copyOf(values);
    }

    /**
     * Copies the values to an immutable array, checking the length and each element.
     *
     * @param values the values, none of which is {@code null}
     * @param length the length of the array
     * @param check the check applied to each element
     * @param <T> the type of a value
     * @return the array
     * @throws IllegalArgumentException if the length is wrong or an element is invalid
     */
    public static <T> List<T> copyArray(
            Collection<? extends T> values, int length, UnaryOperator<T> check) {
        checkLength(values.size(), length);
        return copyList(values, check);
    }

    /**
     * Creates a checker for an array.
     *
     * @param length the length of the array
     * @param check the check applied to each element
     * @param <T> the type of an element
     * @return the checker
     */
    public static <T> UnaryOperator<List<T>> arrayChecker(int length, UnaryOperator<T> check) {
        return values -> copyArray(values, length, check);
    }

    /**
     * Checks the length of an array of values that are stored without boxing.
     *
     * @param <L> the type of the array
     * @param values the array
     * @param length the length of its type
     * @return the array
     * @throws IllegalArgumentException if the length is wrong
     */
    public static <L extends List<?>> L checkArray(L values, int length) {
        checkLength(values.size(), length);
        return values;
    }

    /**
     * Checks the length of an array.
     *
     * @param actual the length
     * @param expected the length of its type
     * @throws IllegalArgumentException if they are not equal
     */
    public static void checkLength(int actual, int expected) {
        if (actual != expected) {
            throw new IllegalArgumentException(
                    "an array of " + actual + " elements, not " + expected);
        }
    }

    /**
     * The codec of a list or an array.
     *
     * @param <T> the type of an element
     */
    private static final class ListCodec<T> implements Codec<List<T>> {

        /** The codec of an element. */
        private final Codec<T> element;

        /** The length of an array, or -1 for a list. */
        private final int length;

        /**
         * Creates a new codec of a list or an array.
         *
         * @param element the codec of an element
         * @param length the length of an array, or -1 for a list
         */
        ListCodec(Codec<T> element, int length) {
            this.element = element;
            this.length = length;
        }

        @Override
        public int size() {
            if (this.length < 0 || this.element.size() < 0) {
                return VARIABLE;
            }
            if (this.element.isBit()) {
                return (this.length + 7) >>> 3;
            }
            return Math.multiplyExact(this.length, this.element.size());
        }

        @Override
        public void encode(List<T> value, Writer writer) {
            if (this.length < 0) {
                Elements.encodeList(value, this.element, writer);
            } else {
                checkLength(value.size(), this.length);
                Elements.encodeArray(value, this.element, writer);
            }
        }

        @Override
        public List<T> decode(byte[] bytes, int start, int end, int levels) throws DecodeException {
            List<T> values =
                    this.length < 0
                            ? Elements.decodeList(bytes, start, end, this.element, levels)
                            : Elements.decodeArray(
                                    bytes, start, end, this.length, this.element, levels);
            return Collections.unmodifiableList(values);
        }

        @Override
        public void validate(byte[] bytes, int start, int end, int levels) throws DecodeException {
            if (this.length < 0) {
                Elements.validateList(bytes, start, end, this.element, levels);
            } else {
                Elements.validateArray(bytes, start, end, this.length, this.element, levels);
            }
        }

        @Override
        public int compare(List<T> a, List<T> b) {
            int common = Math.min(a.size(), b.size());
            for (int index = 0; index < common; index++) {
                int order = this.element.compare(a.get(index), b.get(index));
                if (order != 0) {
                    return order;
                }
            }
            return Integer.compare(a.size(), b.size());
        }

        @Override
        public boolean equal(List<T> a, List<T> b) {
            if (a.size() != b.size()) {
                return false;
            }
            for (int index = 0; index < a.size(); index++) {
                if (!this.element.equal(a.get(index), b.get(index))) {
                    return false;
                }
            }
            return true;
        }

        @Override
        public int hash(List<T> value) {
            int hash = 1;
            for (T element : value) {
                hash = 31 * hash + this.element.hash(element);
            }
            return hash;
        }

        @Override
        public void format(List<T> value, StringBuilder text) {
            formatAll(value, this.element, text);
        }

        @Override
        public void writeJson(List<T> value, JsonWriter writer) {
            writer.beginArray();
            for (T element : value) {
                this.element.writeJson(element, writer);
            }
            writer.endArray();
        }

        @Override
        public List<T> readJson(JsonReader reader) throws JsonException {
            List<T> values = new ArrayList<>();
            reader.beginArray();
            while (reader.hasNext()) {
                if (this.length >= 0 && values.size() == this.length) {
                    throw reader.error("an array with more than " + this.length + " elements");
                }
                values.add(this.element.readJson(reader));
            }
            reader.endArray();
            if (this.length >= 0 && values.size() != this.length) {
                throw reader.error(
                        "an array of " + values.size() + " elements, not " + this.length);
            }
            return Collections.unmodifiableList(values);
        }
    }

    //
    // Sets
    //

    /**
     * Creates the codec of a set.
     *
     * @param element the codec of an element
     * @param <T> the type of an element
     * @return the codec
     */
    public static <T> Codec<SortedSet<T>> set(Codec<T> element) {
        return new SetCodec<>(element);
    }

    /**
     * Copies the values to an immutable set, in the order of the codec.
     *
     * @param values the values, none of which is {@code null}
     * @param element the codec of an element
     * @param <T> the type of an element
     * @return the set
     */
    public static <T> SortedSet<T> copySet(Collection<? extends T> values, Codec<T> element) {
        SortedSet<T> set = new TreeSet<>(element::compare);
        for (T value : values) {
            set.add(Objects.requireNonNull(value));
        }
        return Collections.unmodifiableSortedSet(set);
    }

    /**
     * Copies the values to an immutable set, checking each element.
     *
     * @param values the values, none of which is {@code null}
     * @param element the codec of an element
     * @param check the check applied to each element
     * @param <T> the type of an element
     * @return the set
     */
    public static <T> SortedSet<T> copySet(
            Collection<? extends T> values, Codec<T> element, UnaryOperator<T> check) {
        SortedSet<T> set = new TreeSet<>(element::compare);
        for (T value : values) {
            set.add(check.apply(Objects.requireNonNull(value)));
        }
        return Collections.unmodifiableSortedSet(set);
    }

    /**
     * Creates a checker for a set.
     *
     * @param element the codec of an element
     * @param check the check applied to each element
     * @param <T> the type of an element
     * @return the checker
     */
    public static <T> UnaryOperator<SortedSet<T>> setChecker(
            Codec<T> element, UnaryOperator<T> check) {
        return values -> copySet(values, element, check);
    }

    /**
     * The codec of a set.
     *
     * @param <T> the type of an element
     */
    private static final class SetCodec<T> implements Codec<SortedSet<T>> {

        /** The codec of an element. */
        private final Codec<T> element;

        /**
         * Creates a new codec of a set.
         *
         * @param element the codec of an element
         */
        SetCodec(Codec<T> element) {
            this.element = element;
        }

        @Override
        public int size() {
            return VARIABLE;
        }

        @Override
        public void encode(SortedSet<T> value, Writer writer) {
            checkOrder(value, this.element);
            Elements.encodeList(value, this.element, writer);
        }

        @Override
        public SortedSet<T> decode(byte[] bytes, int start, int end, int levels)
                throws DecodeException {
            List<T> values = Elements.decodeList(bytes, start, end, this.element, levels);
            SortedSet<T> set = new TreeSet<>(this.element::compare);
            T last = null;
            for (T value : values) {
                if (last != null && this.element.compare(last, value) >= 0) {
                    throw new DecodeException(Reason.INVALID_SET);
                }
                set.add(value);
                last = value;
            }
            return Collections.unmodifiableSortedSet(set);
        }

        @Override
        public int compare(SortedSet<T> a, SortedSet<T> b) {
            return compareAll(a, b, this.element);
        }

        @Override
        public boolean equal(SortedSet<T> a, SortedSet<T> b) {
            return compareAll(a, b, this.element) == 0;
        }

        @Override
        public int hash(SortedSet<T> value) {
            int hash = 1;
            for (T element : value) {
                hash = 31 * hash + this.element.hash(element);
            }
            return hash;
        }

        @Override
        public void format(SortedSet<T> value, StringBuilder text) {
            formatAll(value, this.element, text);
        }

        @Override
        public void writeJson(SortedSet<T> value, JsonWriter writer) {
            writer.beginArray();
            for (T element : value) {
                this.element.writeJson(element, writer);
            }
            writer.endArray();
        }

        @Override
        public SortedSet<T> readJson(JsonReader reader) throws JsonException {
            SortedSet<T> set = new TreeSet<>(this.element::compare);
            reader.beginArray();
            while (reader.hasNext()) {
                if (!set.add(this.element.readJson(reader))) {
                    throw reader.error("a repeated element");
                }
            }
            reader.endArray();
            return Collections.unmodifiableSortedSet(set);
        }
    }

    //
    // Maps
    //

    /**
     * Creates the codec of a map.
     *
     * @param key the codec of a key
     * @param value the codec of a value
     * @param <K> the type of a key
     * @param <V> the type of a value
     * @return the codec
     */
    public static <K, V> Codec<SortedMap<K, V>> map(Codec<K> key, Codec<V> value) {
        return new MapCodec<>(key, value);
    }

    /**
     * Copies the entries to an immutable map, in the order of the codec of a key.
     *
     * @param entries the entries, none of which has a {@code null}
     * @param key the codec of a key
     * @param <K> the type of a key
     * @param <V> the type of a value
     * @return the map
     */
    public static <K, V> SortedMap<K, V> copyMap(
            Map<? extends K, ? extends V> entries, Codec<K> key) {
        SortedMap<K, V> map = new TreeMap<>(key::compare);
        for (Map.Entry<? extends K, ? extends V> entry : entries.entrySet()) {
            map.put(
                    Objects.requireNonNull(entry.getKey()),
                    Objects.requireNonNull(entry.getValue()));
        }
        return Collections.unmodifiableSortedMap(map);
    }

    /**
     * Copies the entries to an immutable map, checking keys and values as given.
     *
     * @param entries the entries, none of which has a {@code null}
     * @param key the codec of a key
     * @param checkKey the check applied to each key, or {@code null}
     * @param checkValue the check applied to each value, or {@code null}
     * @param <K> the type of a key
     * @param <V> the type of a value
     * @return the map
     */
    public static <K, V> SortedMap<K, V> copyMap(
            Map<? extends K, ? extends V> entries,
            Codec<K> key,
            UnaryOperator<K> checkKey,
            UnaryOperator<V> checkValue) {
        SortedMap<K, V> map = new TreeMap<>(key::compare);
        for (Map.Entry<? extends K, ? extends V> entry : entries.entrySet()) {
            K k = Objects.requireNonNull(entry.getKey());
            V v = Objects.requireNonNull(entry.getValue());
            map.put(
                    checkKey == null ? k : checkKey.apply(k),
                    checkValue == null ? v : checkValue.apply(v));
        }
        return Collections.unmodifiableSortedMap(map);
    }

    /**
     * Creates a checker for a map.
     *
     * @param key the codec of a key
     * @param checkKey the check applied to each key, or {@code null}
     * @param checkValue the check applied to each value, or {@code null}
     * @param <K> the type of a key
     * @param <V> the type of a value
     * @return the checker
     */
    public static <K, V> UnaryOperator<SortedMap<K, V>> mapChecker(
            Codec<K> key, UnaryOperator<K> checkKey, UnaryOperator<V> checkValue) {
        return entries -> copyMap(entries, key, checkKey, checkValue);
    }

    /**
     * The codec of a map.
     *
     * <p>A map without entries has no bytes. A map with entries stores the end of its keys, then
     * its keys as a list, then its values as an array.
     *
     * @param <K> the type of a key
     * @param <V> the type of a value
     */
    private static final class MapCodec<K, V> implements Codec<SortedMap<K, V>> {

        /** The codec of a key. */
        private final Codec<K> key;

        /** The codec of a value. */
        private final Codec<V> value;

        /**
         * Creates a new codec of a map.
         *
         * @param key the codec of a key
         * @param value the codec of a value
         */
        MapCodec(Codec<K> key, Codec<V> value) {
            this.key = key;
            this.value = value;
        }

        @Override
        public int size() {
            return VARIABLE;
        }

        @Override
        public void encode(SortedMap<K, V> value, Writer writer) {
            encodeMap(value, this.key, this.value, writer);
        }

        @Override
        public SortedMap<K, V> decode(byte[] bytes, int start, int end, int levels)
                throws DecodeException {
            SortedMap<K, V> map = new TreeMap<>(this.key::compare);
            if (start == end) {
                return Collections.unmodifiableSortedMap(map);
            }
            Read.checkMinSize(start, end, 4);
            long keysEnd = Integer.toUnsignedLong(Read.u32(bytes, start));
            if (keysEnd <= 4 || keysEnd > end - start) {
                throw new DecodeException(Reason.INVALID_MAP);
            }
            int values = start + (int) keysEnd;
            List<K> keys = Elements.decodeList(bytes, start + 4, values, this.key, levels);
            List<V> entries =
                    Elements.decodeArray(bytes, values, end, keys.size(), this.value, levels);
            K last = null;
            for (int index = 0; index < keys.size(); index++) {
                K key = keys.get(index);
                if (last != null && this.key.compare(last, key) >= 0) {
                    throw new DecodeException(Reason.INVALID_MAP);
                }
                map.put(key, entries.get(index));
                last = key;
            }
            return Collections.unmodifiableSortedMap(map);
        }

        @Override
        public void validate(byte[] bytes, int start, int end, int levels) throws DecodeException {
            if (start == end) {
                return;
            }
            Read.checkMinSize(start, end, 4);
            long keysEnd = Integer.toUnsignedLong(Read.u32(bytes, start));
            if (keysEnd <= 4 || keysEnd > end - start) {
                throw new DecodeException(Reason.INVALID_MAP);
            }
            int values = start + (int) keysEnd;
            List<K> keys = Elements.decodeList(bytes, start + 4, values, this.key, levels);
            Elements.validateArray(bytes, values, end, keys.size(), this.value, levels);
            for (int index = 1; index < keys.size(); index++) {
                if (this.key.compare(keys.get(index - 1), keys.get(index)) >= 0) {
                    throw new DecodeException(Reason.INVALID_MAP);
                }
            }
        }

        @Override
        public int compare(SortedMap<K, V> a, SortedMap<K, V> b) {
            Iterator<Map.Entry<K, V>> x = a.entrySet().iterator();
            Iterator<Map.Entry<K, V>> y = b.entrySet().iterator();
            while (x.hasNext() && y.hasNext()) {
                Map.Entry<K, V> p = x.next();
                Map.Entry<K, V> q = y.next();
                int order = this.key.compare(p.getKey(), q.getKey());
                if (order == 0) {
                    order = this.value.compare(p.getValue(), q.getValue());
                }
                if (order != 0) {
                    return order;
                }
            }
            return Boolean.compare(x.hasNext(), y.hasNext());
        }

        @Override
        public boolean equal(SortedMap<K, V> a, SortedMap<K, V> b) {
            if (a.size() != b.size()) {
                return false;
            }
            Iterator<Map.Entry<K, V>> y = b.entrySet().iterator();
            for (Map.Entry<K, V> p : a.entrySet()) {
                Map.Entry<K, V> q = y.next();
                if (!this.key.equal(p.getKey(), q.getKey())
                        || !this.value.equal(p.getValue(), q.getValue())) {
                    return false;
                }
            }
            return true;
        }

        @Override
        public int hash(SortedMap<K, V> value) {
            int hash = 1;
            for (Map.Entry<K, V> entry : value.entrySet()) {
                hash =
                        31 * hash
                                + (this.key.hash(entry.getKey())
                                        ^ this.value.hash(entry.getValue()));
            }
            return hash;
        }

        @Override
        public void format(SortedMap<K, V> value, StringBuilder text) {
            text.append('{');
            boolean isFirst = true;
            for (Map.Entry<K, V> entry : value.entrySet()) {
                if (!isFirst) {
                    text.append(", ");
                }
                this.key.format(entry.getKey(), text);
                text.append('=');
                this.value.format(entry.getValue(), text);
                isFirst = false;
            }
            text.append('}');
        }

        @Override
        public void writeJson(SortedMap<K, V> value, JsonWriter writer) {
            if (this.key.isTextKey()) {
                writer.beginObject();
                for (Map.Entry<K, V> entry : value.entrySet()) {
                    writer.name(this.key.toKey(entry.getKey()));
                    this.value.writeJson(entry.getValue(), writer);
                }
                writer.endObject();
                return;
            }
            writer.beginArray();
            for (Map.Entry<K, V> entry : value.entrySet()) {
                writer.beginArray();
                this.key.writeJson(entry.getKey(), writer);
                this.value.writeJson(entry.getValue(), writer);
                writer.endArray();
            }
            writer.endArray();
        }

        @Override
        public SortedMap<K, V> readJson(JsonReader reader) throws JsonException {
            SortedMap<K, V> map = new TreeMap<>(this.key::compare);
            if (this.key.isTextKey()) {
                reader.beginObject();
                while (reader.hasNext()) {
                    K key = this.key.fromKey(reader.nextName(), reader);
                    if (map.put(key, this.value.readJson(reader)) != null) {
                        throw reader.error("a repeated key");
                    }
                }
                reader.endObject();
            } else {
                reader.beginArray();
                while (reader.hasNext()) {
                    reader.beginArray();
                    if (!reader.hasNext()) {
                        throw reader.error("an entry without a key");
                    }
                    K key = this.key.readJson(reader);
                    if (!reader.hasNext()) {
                        throw reader.error("an entry without a value");
                    }
                    V value = this.value.readJson(reader);
                    if (reader.hasNext()) {
                        throw reader.error("an entry with more than a key and a value");
                    }
                    reader.endArray();
                    if (map.put(key, value) != null) {
                        throw reader.error("a repeated key");
                    }
                }
                reader.endArray();
            }
            return Collections.unmodifiableSortedMap(map);
        }
    }

    //
    // Optional Values
    //

    /**
     * Checks an optional value when it is present.
     *
     * @param value the optional value
     * @param check the check applied to the value if present
     * @param <T> the type of the value
     * @return the checked optional value
     */
    public static <T> Optional<T> copyOption(Optional<T> value, UnaryOperator<T> check) {
        Objects.requireNonNull(value);
        return value.map(check);
    }

    /**
     * Creates a checker for an optional value.
     *
     * @param check the check applied to the value if present
     * @param <T> the type of the value
     * @return the checker
     */
    public static <T> UnaryOperator<Optional<T>> optionChecker(UnaryOperator<T> check) {
        return value -> copyOption(value, check);
    }

    /**
     * Creates the codec of an optional value, which isn't a struct field.
     *
     * @param base the codec of a value
     * @param <T> the type of a value
     * @return the codec
     */
    public static <T> Codec<Optional<T>> option(Codec<T> base) {
        return new OptionCodec<>(base);
    }

    /**
     * The codec of an optional value.
     *
     * <p>An optional enum is its tag number, or 0 when absent. An optional variant is its bytes,
     * or no bytes when absent. Other optional values have a presence byte of 1 then their value,
     * or of 0 then zeros of the size of a value, or no bytes if the values are variable-size.
     *
     * @param <T> the type of a value
     */
    private static final class OptionCodec<T> implements Codec<Optional<T>> {

        /** The codec of a value. */
        private final Codec<T> base;

        /**
         * Creates a new codec of an optional value.
         *
         * @param base the codec of a value
         */
        OptionCodec(Codec<T> base) {
            this.base = base;
        }

        @Override
        public int size() {
            int size = this.base.size();
            return switch (this.base.absence()) {
                case PRESENCE_BYTE -> size < 0 ? VARIABLE : size + 1;
                case ZERO_TAG, EMPTY -> size;
            };
        }

        @Override
        public boolean isOptional() {
            return true;
        }

        @Override
        public void encode(Optional<T> value, Writer writer) {
            encodeOption(value, this.base, writer);
        }

        @Override
        public Optional<T> decode(byte[] bytes, int start, int end, int levels)
                throws DecodeException {
            switch (this.base.absence()) {
                case PRESENCE_BYTE -> {
                    Read.checkMinSize(start, end, 1);
                    byte presence = bytes[start];
                    if (presence == 1) {
                        return Optional.of(this.base.decode(bytes, start + 1, end, levels));
                    }
                    if (presence != 0) {
                        throw new DecodeException(Reason.INVALID_OPTIONAL);
                    }
                    int size = this.base.size();
                    if (size >= 0) {
                        Read.checkSize(start + 1, end, size);
                    }
                    for (int index = start + 1; index < end; index++) {
                        if (bytes[index] != 0) {
                            throw new DecodeException(Reason.INVALID_OPTIONAL);
                        }
                    }
                    if (size < 0 && end != start + 1) {
                        throw new DecodeException(Reason.INVALID_OPTIONAL);
                    }
                    return Optional.empty();
                }
                case ZERO_TAG -> {
                    Read.checkSize(start, end, 2);
                    if (Read.u16(bytes, start) == 0) {
                        return Optional.empty();
                    }
                    return Optional.of(this.base.decode(bytes, start, end, levels));
                }
                default -> {
                    if (start == end) {
                        return Optional.empty();
                    }
                    return Optional.of(this.base.decode(bytes, start, end, levels));
                }
            }
        }

        @Override
        public void validate(byte[] bytes, int start, int end, int levels) throws DecodeException {
            switch (this.base.absence()) {
                case PRESENCE_BYTE -> {
                    Read.checkMinSize(start, end, 1);
                    byte presence = bytes[start];
                    if (presence == 1) {
                        this.base.validate(bytes, start + 1, end, levels);
                        return;
                    }
                    decode(bytes, start, end, levels);
                }
                case ZERO_TAG -> {
                    Read.checkSize(start, end, 2);
                    if (Read.u16(bytes, start) != 0) {
                        this.base.validate(bytes, start, end, levels);
                    }
                }
                default -> {
                    if (start != end) {
                        this.base.validate(bytes, start, end, levels);
                    }
                }
            }
        }

        @Override
        public int compare(Optional<T> a, Optional<T> b) {
            if (a.isEmpty() || b.isEmpty()) {
                return Boolean.compare(a.isPresent(), b.isPresent());
            }
            return this.base.compare(a.get(), b.get());
        }

        @Override
        public boolean equal(Optional<T> a, Optional<T> b) {
            if (a.isEmpty() || b.isEmpty()) {
                return a.isEmpty() == b.isEmpty();
            }
            return this.base.equal(a.get(), b.get());
        }

        @Override
        public int hash(Optional<T> value) {
            return value.isPresent() ? 31 + this.base.hash(value.get()) : 0;
        }

        @Override
        public void format(Optional<T> value, StringBuilder text) {
            if (value.isPresent()) {
                text.append("Optional[");
                this.base.format(value.get(), text);
                text.append(']');
            } else {
                text.append("Optional.empty");
            }
        }

        @Override
        public void writeJson(Optional<T> value, JsonWriter writer) {
            if (this.base.isOptional()) {
                writer.beginArray();
                value.ifPresent(present -> this.base.writeJson(present, writer));
                writer.endArray();
            } else if (value.isPresent()) {
                this.base.writeJson(value.get(), writer);
            } else {
                writer.nullValue();
            }
        }

        @Override
        public Optional<T> readJson(JsonReader reader) throws JsonException {
            if (this.base.isOptional()) {
                reader.beginArray();
                Optional<T> value = Optional.empty();
                if (reader.hasNext()) {
                    value = Optional.of(this.base.readJson(reader));
                    if (reader.hasNext()) {
                        throw reader.error("more than one optional value");
                    }
                }
                reader.endArray();
                return value;
            }
            if (reader.peek() == JsonReader.Token.NULL) {
                reader.nextNull();
                return Optional.empty();
            }
            return Optional.of(this.base.readJson(reader));
        }
    }

    //
    // Support
    //

    /**
     * Checks the values are strictly increasing in the order of the codec.
     *
     * @param values the values, in order
     * @param codec the codec
     * @param <T> the type of a value
     * @throws EncodeException if they are not
     */
    static <T> void checkOrder(Collection<? extends T> values, Codec<T> codec) {
        if (!isInOrder(values, codec)) {
            throw new EncodeException(EncodeException.Reason.REPEATED_KEY);
        }
    }

    /**
     * Checks if the values are strictly increasing in the order of the codec.
     *
     * @param values the values, in order
     * @param codec the codec
     * @param <T> the type of a value
     * @return whether they are
     */
    static <T> boolean isInOrder(Collection<? extends T> values, Codec<T> codec) {
        T last = null;
        for (T value : values) {
            if (last != null && codec.compare(last, value) >= 0) {
                return false;
            }
            last = value;
        }
        return true;
    }

    /**
     * Encodes a map, of any form of its values.
     *
     * @param map the entries, in the order of their keys
     * @param key the codec of a key
     * @param value the encoder of a value
     * @param writer the writer
     * @param <K> the type of a key
     * @param <V> the type of a value
     * @throws EncodeException if the keys are not strictly increasing in the order of their codec
     */
    static <K, V> void encodeMap(
            Map<? extends K, ? extends V> map, Codec<K> key, Encoder<V> value, Writer writer) {
        if (map.isEmpty()) {
            return;
        }
        List<K> keys = new ArrayList<>(map.size());
        List<V> values = new ArrayList<>(map.size());
        map.forEach(
                (k, v) -> {
                    keys.add(k);
                    values.add(v);
                });
        checkOrder(keys, key);
        int start = writer.reserve(4);
        Elements.encodeList(keys, key, writer);
        writer.setInt(start, writer.length() - start);
        Elements.encodeArray(values, value, writer);
    }

    /**
     * Encodes an optional value, of any form of the value.
     *
     * @param value the optional value
     * @param base the encoder of a value
     * @param writer the writer
     * @param <T> the type of a value
     */
    static <T> void encodeOption(Optional<? extends T> value, Encoder<T> base, Writer writer) {
        switch (base.absence()) {
            case PRESENCE_BYTE -> {
                if (value.isPresent()) {
                    writer.writeByte(1);
                    base.encode(value.get(), writer);
                } else {
                    writer.writeByte(0);
                    writer.writeZeros(Math.max(base.size(), 0));
                }
            }
            case ZERO_TAG -> {
                if (value.isPresent()) {
                    base.encode(value.get(), writer);
                } else {
                    writer.writeShort(0);
                }
            }
            case EMPTY -> {
                if (value.isPresent()) {
                    base.encode(value.get(), writer);
                }
            }
        }
    }

    /**
     * Compares two collections in order, with a collection before the collections it starts.
     *
     * @param a the first collection
     * @param b the second collection
     * @param codec the codec of an element
     * @param <T> the type of an element
     * @return the order of {@code a} to {@code b}
     */
    private static <T> int compareAll(Collection<T> a, Collection<T> b, Codec<T> codec) {
        Iterator<T> x = a.iterator();
        Iterator<T> y = b.iterator();
        while (x.hasNext() && y.hasNext()) {
            int order = codec.compare(x.next(), y.next());
            if (order != 0) {
                return order;
            }
        }
        return Boolean.compare(x.hasNext(), y.hasNext());
    }

    /**
     * Appends the text of the elements, in brackets.
     *
     * @param values the elements
     * @param codec the codec of an element
     * @param text the text
     * @param <T> the type of an element
     */
    static <T> void formatAll(Collection<T> values, Codec<T> codec, StringBuilder text) {
        text.append('[');
        boolean isFirst = true;
        for (T value : values) {
            if (!isFirst) {
                text.append(", ");
            }
            codec.format(value, text);
            isFirst = false;
        }
        text.append(']');
    }
}
