package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.github.protopacket.DecodeException;
import io.github.protopacket.Mapped;
import io.github.protopacket.Packet;
import io.github.protopacket.Source;
import io.github.protopacket.Writer;
import io.github.protopacket.types.ByteList;

import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.lang.reflect.Parameter;
import java.util.Arrays;
import java.util.Collection;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;

/**
 * The forms of a generated type, which the tests find by their names: its view, ref, buf, mut and
 * builder.
 */
final class Forms {

    /** The forms of each type, by the schema names of the types. */
    private static final Map<String, Forms> FOUND = new HashMap<>();

    /** The native type. */
    final Class<?> type;

    /** The view interface. */
    final Class<?> view;

    /** The ref. */
    final Class<?> ref;

    /** The buf. */
    final Class<?> buf;

    /** The mut, of a struct only. */
    final Class<?> mut;

    /** The builder. */
    final Class<?> builder;

    /**
     * Finds the forms of the native {@code type}.
     *
     * @param type the native type
     */
    private Forms(Class<?> type) throws ClassNotFoundException {
        this.type = type;
        this.view = form(type, "View");
        this.ref = form(type, "Ref");
        this.buf = form(type, "Buf");
        this.builder = form(type, "Builder");
        Class<?> mut;
        try {
            mut = form(type, "Mut");
        } catch (ClassNotFoundException error) {
            mut = null;
        }
        this.mut = mut;
    }

    /**
     * Gets the forms of the type with the schema {@code name}.
     *
     * @param name the full name of the type in the schema
     * @return the forms
     */
    static Forms of(String name) throws ClassNotFoundException {
        Forms found = FOUND.get(name);
        if (found == null) {
            found = new Forms(Vectors.type(name));
            FOUND.put(name, found);
        }
        return found;
    }

    /**
     * Gets the forms of the native type of the {@code value}.
     *
     * @param value the value, or a case of a variant
     * @return the forms
     */
    static Forms ofValue(Packet value) throws ClassNotFoundException {
        return new Forms(nativeOf(value.getClass()));
    }

    /**
     * Gets the form of the native {@code type} with the {@code suffix}.
     *
     * @param type the native type
     * @param suffix the suffix of the form
     * @return the class of the form
     */
    private static Class<?> form(Class<?> type, String suffix) throws ClassNotFoundException {
        return Class.forName(type.getName() + suffix);
    }

    //
    // Construction
    //

    /**
     * Decodes a value.
     *
     * @param bytes the bytes
     * @return the value
     */
    Packet decode(byte[] bytes) throws DecodeException {
        return (Packet) callStatic(this.type, "decode", bytes);
    }

    /**
     * Creates a ref of the bytes, which it checks.
     *
     * @param bytes the bytes
     * @param start the start
     * @param end the end
     * @return the ref
     */
    Object ref(byte[] bytes, int start, int end) throws DecodeException {
        return callStatic(this.ref, "of", bytes, start, end);
    }

    /**
     * Creates a buf of a copy of the bytes, which it checks.
     *
     * @param bytes the bytes
     * @return the buf
     */
    Object buf(byte[] bytes) throws DecodeException {
        return callStatic(this.buf, "of", bytes);
    }

    /**
     * Creates a buf of any form of a value.
     *
     * @param value the value
     * @return the buf
     */
    Object bufFrom(Object value) throws DecodeException {
        return callStatic(this.buf, "from", value);
    }

    /**
     * Creates a mut of the bytes, which it checks.
     *
     * @param bytes the bytes
     * @param start the start
     * @param end the end
     * @return the mut
     */
    Object mut(byte[] bytes, int start, int end) throws DecodeException {
        return callStatic(this.mut, "of", bytes, start, end);
    }

    //
    // Getters
    //

    /**
     * Gets the getter of the view interface with the {@code name}, escaped with a trailing {@code
     * _} if it is named like another function.
     *
     * @param name the name
     * @return the getter, or {@code null} if there is none
     */
    Method getter(String name) {
        for (String candidate : List.of(name + "_", name)) {
            for (Method method : this.view.getDeclaredMethods()) {
                if (method.getName().equals(candidate) && method.getParameterCount() == 0) {
                    return method;
                }
            }
        }
        return null;
    }

    /**
     * Gets the getters of a view interface.
     *
     * @param view the view interface
     * @return the getters
     */
    static List<Method> getters(Class<?> view) {
        return Arrays.stream(view.getDeclaredMethods())
                .filter(
                        (Method method) ->
                                method.getParameterCount() == 0
                                        && !method.isSynthetic()
                                        && !Modifier.isStatic(method.getModifiers()))
                .toList();
    }

    /**
     * Gets the view interface a native value implements, through the interface of its variant.
     *
     * @param type the native type, or a case of a variant
     * @return the view interface, or {@code null} if it has none
     */
    static Class<?> viewOf(Class<?> type) {
        Class<?> native_ = nativeOf(type);
        try {
            Class<?> view = form(native_, "View");
            return view.isAssignableFrom(type) ? view : null;
        } catch (ClassNotFoundException error) {
            return null;
        }
    }

    /**
     * Gets the native type of a value, which is the variant of a case.
     *
     * @param type the type of the value
     * @return the native type
     */
    private static Class<?> nativeOf(Class<?> type) {
        Class<?> enclosing = type.getEnclosingClass();
        return type.isRecord() && enclosing != null && enclosing.isInterface() ? enclosing : type;
    }

    //
    // Builders
    //

    /**
     * Creates a builder of the native {@code value}, with a builder of each value it holds.
     *
     * @param value the value
     * @return the builder
     */
    static Object builder(Packet value) throws Exception {
        Forms forms = ofValue(value);
        if (value.getClass().isRecord()) {
            return caseBuilder(forms, (Record) value);
        }
        Object builder;
        if (forms.isMessage()) {
            builder =
                    forms.builder
                            .getConstructor(Collection.class)
                            .newInstance(call(value, "unknownFields"));
        } else {
            Constructor<?> constructor = forms.builder.getConstructors()[0];
            Parameter[] params = constructor.getParameters();
            Object[] args = new Object[params.length];
            for (int index = 0; index < params.length; index++) {
                args[index] = builderArg(call(value, params[index].getName()));
            }
            builder = constructor.newInstance(args);
        }
        for (Method setter : forms.builder.getMethods()) {
            if (!setter.getName().startsWith("set") || setter.getParameterCount() != 1) {
                continue;
            }
            Optional<Object> field = forms.field(value, setter.getName().substring(3));
            if (field.isPresent()) {
                invoke(setter, builder, builderArg(field.get()));
            }
        }
        return builder;
    }

    /**
     * Gets the value of the field of a native value or a form, whose functions have the {@code
     * upper} name.
     *
     * @param value the value
     * @param upper the name of the field with its first letter uppercase
     * @return the value of the field, or empty if it is absent
     */
    Optional<Object> field(Object value, String upper) throws Exception {
        Method getter = getter(Character.toLowerCase(upper.charAt(0)) + upper.substring(1));
        assertNotNull(getter, upper);
        Method has = getter("has" + upper);
        if (has == null) {
            return Optional.of(getter.invoke(value));
        }
        if (!(boolean) has.invoke(value)) {
            return Optional.empty();
        }
        return Optional.of(((Optional<?>) getter.invoke(value)).orElseThrow());
    }

    /**
     * Checks if the native type is a message.
     *
     * @return whether it is
     */
    boolean isMessage() {
        return getter("unknownFields") != null;
    }

    /**
     * Creates the builder of the case of a variant.
     *
     * @param forms the forms of the variant
     * @param value the case
     * @return the builder
     */
    private static Object caseBuilder(Forms forms, Record value) throws Exception {
        String name = value.getClass().getSimpleName();
        if (name.equals("Unrecognized")) {
            return callStatic(
                    forms.builder,
                    "unrecognized",
                    call(value, "tagNumber"),
                    (ByteList) call(value, "value"));
        }
        boolean hasValue = value.getClass().getRecordComponents().length == 1;
        String stripped = name.endsWith("_") ? name.substring(0, name.length() - 1) : name;
        for (Method factory : forms.builder.getMethods()) {
            String factoryName = factory.getName();
            if (factoryName.endsWith("_")) {
                factoryName = factoryName.substring(0, factoryName.length() - 1);
            }
            if (Modifier.isStatic(factory.getModifiers())
                    && factoryName.equalsIgnoreCase(stripped)
                    && factory.getParameterCount() == (hasValue ? 1 : 0)) {
                return hasValue
                        ? invoke(factory, null, builderArg(call(value, "value")))
                        : invoke(factory, null);
            }
        }
        throw new AssertionError("no factory of " + name);
    }

    /**
     * Gets the argument of a builder of a native value, with a builder of each value it holds.
     *
     * @param value the native value
     * @return the argument
     */
    static Object builderArg(Object value) {
        if (!holdsPacket(value)) {
            return value;
        }
        return switch (value) {
            case Packet packet -> {
                try {
                    yield builder(packet);
                } catch (Exception error) {
                    throw new AssertionError(error);
                }
            }
            case Optional<?> optional -> optional.map(Forms::builderArg);
            case List<?> list -> Mapped.list(list, Forms::builderArg);
            case Map<?, ?> map -> Mapped.values(map, Forms::builderArg);
            default -> value;
        };
    }

    /**
     * Checks if the {@code value} is or holds a struct, a message or a variant.
     *
     * @param value the value
     * @return whether it does
     */
    private static boolean holdsPacket(Object value) {
        return switch (value) {
            case Packet packet -> viewOf(packet.getClass()) != null;
            case Optional<?> optional -> optional.isPresent() && holdsPacket(optional.get());
            case List<?> list -> !list.isEmpty() && holdsPacket(list.get(0));
            case Map<?, ?> map -> !map.isEmpty() && holdsPacket(map.values().iterator().next());
            default -> false;
        };
    }

    //
    // Checks
    //

    /**
     * Checks that the {@code actual} value is the {@code expected} native value, through every
     * getter of the views of the values it holds.
     *
     * @param expected the native value
     * @param actual the value of a form
     * @param path the path of the value, for the messages
     */
    static void assertSameValue(Object expected, Object actual, String path) throws Exception {
        switch (expected) {
            case Packet packet when viewOf(packet.getClass()) != null -> {
                assertArrayEquals(packet.encode(), encode(actual), path);
                for (Method getter : getters(viewOf(packet.getClass()))) {
                    assertSameValue(
                            getter.invoke(expected),
                            getter.invoke(actual),
                            path + "." + getter.getName());
                }
            }
            case Optional<?> optional -> {
                Optional<?> other = (Optional<?>) actual;
                assertEquals(optional.isPresent(), other.isPresent(), path);
                if (optional.isPresent()) {
                    assertSameValue(optional.get(), other.get(), path + ".get");
                }
            }
            case List<?> list -> {
                List<?> other = (List<?>) actual;
                assertEquals(list.size(), other.size(), path);
                Iterator<?> iterator = other.iterator();
                for (int index = 0; index < list.size(); index++) {
                    assertSameValue(list.get(index), other.get(index), path + "[" + index + "]");
                    assertSameValue(list.get(index), iterator.next(), path + "[" + index + "]");
                }
            }
            case Set<?> set -> {
                Set<?> other = (Set<?>) actual;
                assertEquals(set.size(), other.size(), path);
                Iterator<?> iterator = other.iterator();
                for (Object element : set) {
                    assertSameValue(element, iterator.next(), path + "{}");
                    assertTrue(other.contains(element), path + " has " + element);
                }
            }
            case Map<?, ?> map -> {
                Map<?, ?> other = (Map<?, ?>) actual;
                assertEquals(map.size(), other.size(), path);
                Iterator<? extends Map.Entry<?, ?>> iterator = other.entrySet().iterator();
                for (Map.Entry<?, ?> entry : map.entrySet()) {
                    Map.Entry<?, ?> next = iterator.next();
                    assertSameValue(entry.getKey(), next.getKey(), path + ".key");
                    assertSameValue(entry.getValue(), next.getValue(), path + ".value");
                    assertTrue(other.containsKey(entry.getKey()), path + " has " + entry.getKey());
                    assertSameValue(entry.getValue(), other.get(entry.getKey()), path + ".get");
                }
            }
            default -> assertEquals(expected, actual, path);
        }
    }

    /**
     * Checks that the {@code source} encodes to the {@code bytes}, after the bytes a writer already
     * has, in a writer whose buffer holds other bytes, so every byte of the encoding is written.
     *
     * @param bytes the bytes
     * @param source a form of a value
     */
    static void assertEncodes(byte[] bytes, Object source) {
        byte[] before = {(byte) 0xAB, (byte) 0xCD, (byte) 0xEF};
        for (byte fill : new byte[] {0x00, (byte) 0xFF, (byte) 0xAA}) {
            byte[] filled = new byte[bytes.length + 8];
            Arrays.fill(filled, fill);
            Writer writer = new Writer();
            writer.writeBytes(filled);
            writer.clear();
            writer.writeBytes(before);
            ((Source<?>) source).encodeTo(writer);
            byte[] written = writer.toByteArray();
            assertArrayEquals(before, Arrays.copyOf(written, 3), "fill: " + fill);
            assertArrayEquals(
                    bytes, Arrays.copyOfRange(written, 3, written.length), "fill: " + fill);
        }
    }

    /**
     * Encodes any form of a value.
     *
     * @param source the form
     * @return the bytes
     */
    static byte[] encode(Object source) {
        Writer writer = new Writer();
        ((Source<?>) source).encodeTo(writer);
        return writer.toByteArray();
    }

    /**
     * Gets the {@code bytes} with other bytes before and after them.
     *
     * @param bytes the bytes
     * @return the bytes, from the offset 3
     */
    static byte[] padded(byte[] bytes) {
        byte[] padded = new byte[bytes.length + 5];
        Arrays.fill(padded, (byte) 0x5A);
        System.arraycopy(bytes, 0, padded, 3, bytes.length);
        return padded;
    }

    //
    // Reflection
    //

    /**
     * Calls the public function of the {@code target} with the {@code name} and the number of the
     * {@code args}.
     *
     * @param target the object
     * @param name the name
     * @param args the arguments
     * @return the result
     */
    static Object call(Object target, String name, Object... args) throws Exception {
        return invoke(find(target.getClass(), name, args.length, false), target, args);
    }

    /**
     * Calls the static function of the {@code type} with the {@code name} and the number of the
     * {@code args}.
     *
     * @param type the type
     * @param name the name
     * @param args the arguments
     * @return the result
     */
    static Object callStatic(Class<?> type, String name, Object... args) throws DecodeException {
        try {
            return invoke(find(type, name, args.length, true), null, args);
        } catch (DecodeException | RuntimeException error) {
            throw error;
        } catch (Exception error) {
            throw new AssertionError(error);
        }
    }

    /**
     * Finds the public function of the {@code type} with the {@code name} and the {@code count} of
     * parameters.
     *
     * @param type the type
     * @param name the name
     * @param count the number of parameters
     * @param isStatic whether it is static
     * @return the function
     */
    private static Method find(Class<?> type, String name, int count, boolean isStatic)
            throws NoSuchMethodException {
        for (Method method : type.getMethods()) {
            Class<?>[] params = method.getParameterTypes();
            boolean isBytes = params.length == 1 && params[0] == byte[].class;
            if (method.getName().equals(name)
                    && method.getParameterCount() == count
                    && Modifier.isStatic(method.getModifiers()) == isStatic
                    && (!isStatic || count != 1 || isBytes || name.equals("from"))) {
                return method;
            }
        }
        throw new NoSuchMethodException(type.getName() + "." + name + "/" + count);
    }

    /**
     * Invokes the {@code method}, with the error it throws.
     *
     * @param method the method
     * @param target the object, or {@code null} for a static method
     * @param args the arguments
     * @return the result
     */
    static Object invoke(Method method, Object target, Object... args) throws Exception {
        try {
            return method.invoke(target, args);
        } catch (InvocationTargetException error) {
            switch (error.getCause()) {
                case Exception cause -> throw cause;
                case Error fatal -> throw fatal;
                default -> throw error;
            }
        }
    }
}
