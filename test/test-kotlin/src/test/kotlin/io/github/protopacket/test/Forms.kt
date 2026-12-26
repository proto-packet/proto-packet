package io.github.protopacket.test

import io.github.protopacket.Mapped
import io.github.protopacket.Packet
import io.github.protopacket.Source
import io.github.protopacket.Writer
import io.github.protopacket.types.ByteList
import java.lang.reflect.Constructor
import java.lang.reflect.InvocationTargetException
import java.lang.reflect.Method
import java.lang.reflect.Modifier
import java.util.Optional
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue

/**
 * The forms of a generated type, which the tests find by their names: its view, ref, buf, mut and
 * builder.
 *
 * They are found the way Java finds them. Kotlin adds a `-` and a hash to the name of a function
 * that takes or returns an unsigned number, which [Forms.nameOf] removes.
 */
class Forms private constructor(val type: Class<*>) {

    /** The view interface. */
    val view: Class<*> = form(type, "View")

    /** The ref. */
    val ref: Class<*> = form(type, "Ref")

    /** The buf. */
    val buf: Class<*> = form(type, "Buf")

    /** The mut, of a struct only. */
    val mut: Class<*>? =
        try {
            form(type, "Mut")
        } catch (_: ClassNotFoundException) {
            null
        }

    /** The builder. */
    val builder: Class<*> = form(type, "Builder")

    /** Decodes a value from the [bytes]. */
    fun decode(bytes: ByteArray): Packet = callStatic(this.type, "decode", bytes) as Packet

    /** Creates a ref of the [bytes] from the [start] to the [end], which it checks. */
    fun ref(bytes: ByteArray, start: Int, end: Int): Any =
        callStatic(this.ref, "of", bytes, start, end)

    /** Creates a buf of a copy of the [bytes], which it checks. */
    fun buf(bytes: ByteArray): Any = callStatic(this.buf, "of", bytes)

    /** Creates a buf of any form of the [value]. */
    fun bufFrom(value: Any): Any = callStatic(this.buf, "from", value)

    /** Creates a mut of the [bytes] from the [start] to the [end], which it checks. */
    fun mut(bytes: ByteArray, start: Int, end: Int): Any =
        callStatic(checkNotNull(this.mut), "of", bytes, start, end)

    companion object {

        /** The forms of each type, by the schema names of the types. */
        private val FOUND: MutableMap<String, Forms> = HashMap()

        /** Gets the forms of the type with the schema [name]. */
        fun of(name: String): Forms = FOUND.getOrPut(name) { Forms(typeOf(name)) }

        /** Gets the forms of the native type of the [value], or of the variant of a case. */
        fun ofValue(value: Packet): Forms = Forms(nativeOf(value.javaClass))

        /** Gets the form of the native [type] with the [suffix]. */
        private fun form(type: Class<*>, suffix: String): Class<*> =
            Class.forName(type.name + suffix)

        /** Gets the native type of a value of the [type], which is the variant of a case. */
        private fun nativeOf(type: Class<*>): Class<*> {
            val enclosing: Class<*>? = type.enclosingClass
            return if (enclosing != null && enclosing.isInterface) enclosing else type
        }

        /** Checks if the value of the [type] is a case of a variant. */
        fun isCase(type: Class<*>): Boolean = nativeOf(type) != type

        /** Gets the view interface a native value of the [type] implements, if it has one. */
        fun viewOf(type: Class<*>): Class<*>? =
            try {
                val view: Class<*> = form(nativeOf(type), "View")
                if (view.isAssignableFrom(type)) view else null
            } catch (_: ClassNotFoundException) {
                null
            }

        /** Gets the name of the [method] in Kotlin. */
        fun nameOf(method: Method): String = method.name.substringBefore('-')

        /** Gets the getters of the [view] interface. */
        fun getters(view: Class<*>): List<Method> =
            view.declaredMethods.filter { method: Method ->
                method.parameterCount == 0 &&
                    !method.isSynthetic &&
                    !Modifier.isStatic(method.modifiers)
            }

        /** Gets the value of the property with the [name] of the [target]. */
        fun property(target: Any, name: String): Any? {
            val upper: String = name.replaceFirstChar { char: Char -> char.uppercaseChar() }
            for (candidate in listOf("get$upper", name)) {
                val getter: Method? =
                    target.javaClass.methods.find { method: Method ->
                        nameOf(method) == candidate && method.parameterCount == 0
                    }
                if (getter != null) {
                    return invoke(getter, target)
                }
            }
            throw NoSuchMethodException("${target.javaClass.name}.$name")
        }

        //
        // Builders
        //

        /** Creates a builder of the native [value], with a builder of each value it holds. */
        fun builder(value: Packet): Any {
            val forms: Forms = ofValue(value)
            if (isCase(value.javaClass)) {
                return caseBuilder(forms, value)
            }
            val constructor: Constructor<*> =
                forms.builder.declaredConstructors
                    .filter { constructor: Constructor<*> ->
                        !constructor.isSynthetic &&
                            constructor.parameterTypes.none {
                                it.simpleName == "DefaultConstructorMarker"
                            }
                    }
                    .maxBy { constructor: Constructor<*> -> constructor.parameterCount }
            val args: Array<Any?> =
                constructor.parameters
                    .map { param -> builderArg(property(value, param.name)) }
                    .toTypedArray()
            return construct(constructor, args)
        }

        /** Creates the builder of the [value] of a case of a variant, of its [forms]. */
        private fun caseBuilder(forms: Forms, value: Packet): Any {
            val name: String = value.javaClass.simpleName
            if (name == "Unrecognized") {
                return callStatic(
                    forms.builder,
                    "unrecognized",
                    call(value, "tagNumber"),
                    property(value, "value") as ByteList,
                )
            }
            val hasValue: Boolean = value.javaClass.methods.any { nameOf(it) == "getValue" }
            for (factory in forms.builder.methods) {
                if (
                    Modifier.isStatic(factory.modifiers) &&
                        nameOf(factory).trimEnd('_').equals(name.trimEnd('_'), ignoreCase = true) &&
                        factory.parameterCount == (if (hasValue) 1 else 0)
                ) {
                    return if (hasValue) {
                        checkNotNull(invoke(factory, null, builderArg(property(value, "value"))))
                    } else {
                        checkNotNull(invoke(factory, null))
                    }
                }
            }
            throw AssertionError("no factory of $name")
        }

        /** Gets the argument of a builder of the native [value], with a builder of each value. */
        fun builderArg(value: Any?): Any? {
            if (!holdsPacket(value)) {
                return value
            }
            return when (value) {
                is Packet -> builder(value)
                is Optional<*> -> value.map { builderArg(it) }
                is List<*> -> Mapped.list(value.toList()) { builderArg(it) }
                is Map<*, *> -> Mapped.values(value.toMap()) { builderArg(it) }
                else -> value
            }
        }

        /** Checks if the [value] is or holds a struct, a message or a variant. */
        private fun holdsPacket(value: Any?): Boolean =
            when (value) {
                is Packet -> viewOf(value.javaClass) != null
                is Optional<*> -> value.isPresent && holdsPacket(value.get())
                is List<*> -> value.isNotEmpty() && holdsPacket(value[0])
                is Map<*, *> -> value.isNotEmpty() && holdsPacket(value.values.first())
                else -> false
            }

        //
        // Checks
        //

        /**
         * Checks that the [actual] value is the [expected] native value, through every getter of
         * the views of the values it holds, with the [path] of the value in the messages.
         */
        fun assertSameValue(expected: Any?, actual: Any?, path: String) {
            when (expected) {
                is Packet if viewOf(expected.javaClass) != null -> {
                    assertArrayEquals(expected.encode(), encode(checkNotNull(actual)), path)
                    for (getter in getters(checkNotNull(viewOf(expected.javaClass)))) {
                        assertSameValue(
                            invoke(getter, expected),
                            invoke(getter, actual),
                            "$path.${getter.name}",
                        )
                    }
                }
                is Optional<*> -> {
                    val other: Optional<*> = actual as Optional<*>
                    assertEquals(expected.isPresent, other.isPresent, path)
                    if (expected.isPresent) {
                        assertSameValue(expected.get(), other.get(), "$path.get")
                    }
                }
                is List<*> -> {
                    val other: List<*> = actual as List<*>
                    assertEquals(expected.size, other.size, path)
                    val iterator: Iterator<*> = other.iterator()
                    for (index in expected.indices) {
                        assertSameValue(expected[index], other[index], "$path[$index]")
                        assertSameValue(expected[index], iterator.next(), "$path[$index]")
                    }
                }
                is Set<*> -> {
                    @Suppress("UNCHECKED_CAST") val other: Set<Any?> = actual as Set<Any?>
                    assertEquals(expected.size, other.size, path)
                    val iterator: Iterator<*> = other.iterator()
                    for (element in expected) {
                        assertSameValue(element, iterator.next(), "$path{}")
                        assertTrue(other.contains(element), "$path has $element")
                    }
                }
                is Map<*, *> -> {
                    @Suppress("UNCHECKED_CAST") val other: Map<Any?, *> = actual as Map<Any?, *>
                    assertEquals(expected.size, other.size, path)
                    val iterator: Iterator<Map.Entry<*, *>> = other.entries.iterator()
                    for ((key, value) in expected) {
                        val next: Map.Entry<*, *> = iterator.next()
                        assertSameValue(key, next.key, "$path.key")
                        assertSameValue(value, next.value, "$path.value")
                        assertTrue(other.containsKey(key), "$path has $key")
                        assertSameValue(value, other[key], "$path.get")
                    }
                }
                else -> assertEquals(boxed(expected), boxed(actual), path)
            }
        }

        /** Gets the [value] as Java has it, which is the bits of an unsigned number. */
        private fun boxed(value: Any?): Any? =
            when (value) {
                is UByte -> value.toByte()
                is UShort -> value.toShort()
                is UInt -> value.toInt()
                is ULong -> value.toLong()
                else -> value
            }

        /**
         * Checks that the [source] encodes to the [bytes], after the bytes a writer already has, in
         * a writer whose buffer holds other bytes, so every byte of the encoding is written.
         */
        fun assertEncodes(bytes: ByteArray, source: Any) {
            val before: ByteArray = byteArrayOf(0xAB.toByte(), 0xCD.toByte(), 0xEF.toByte())
            for (fill in byteArrayOf(0x00, 0xFF.toByte(), 0xAA.toByte())) {
                val writer = Writer()
                writer.writeBytes(ByteArray(bytes.size + 8) { fill })
                writer.clear()
                writer.writeBytes(before)
                (source as Source<*>).encodeTo(writer)
                val written: ByteArray = writer.toByteArray()
                assertArrayEquals(before, written.copyOf(3), "fill: $fill")
                assertArrayEquals(bytes, written.copyOfRange(3, written.size), "fill: $fill")
            }
        }

        /** Encodes any form of a value, the [source]. */
        fun encode(source: Any): ByteArray {
            val writer = Writer()
            (source as Source<*>).encodeTo(writer)
            return writer.toByteArray()
        }

        /** Gets the [bytes] with other bytes before and after them, from the offset 3. */
        fun padded(bytes: ByteArray): ByteArray {
            val padded = ByteArray(bytes.size + 5) { 0x5A }
            bytes.copyInto(padded, 3)
            return padded
        }

        //
        // Reflection
        //

        /**
         * Calls the public function of the [target] with the [name] and the number of the [args].
         */
        fun call(target: Any, name: String, vararg args: Any?): Any? =
            invoke(find(target.javaClass, name, args.size, false), target, *args)

        /** Calls the static function of the [type] with the [name] and the number of the [args]. */
        fun callStatic(type: Class<*>, name: String, vararg args: Any?): Any =
            checkNotNull(invoke(find(type, name, args.size, true), null, *args))

        /**
         * Finds the public function of the [type] with the [name] and the [count] of parameters,
         * which is static if [isStatic] is.
         */
        private fun find(type: Class<*>, name: String, count: Int, isStatic: Boolean): Method {
            for (method in type.methods) {
                val params: Array<Class<*>> = method.parameterTypes
                val isBytes: Boolean = params.size == 1 && params[0] == ByteArray::class.java
                if (
                    nameOf(method) == name &&
                        method.parameterCount == count &&
                        Modifier.isStatic(method.modifiers) == isStatic &&
                        (!isStatic || count != 1 || isBytes || name == "from")
                ) {
                    return method
                }
            }
            throw NoSuchMethodException("${type.name}.$name/$count")
        }

        /** Invokes the [method] on the [target] with the [args], with the error it throws. */
        fun invoke(method: Method, target: Any?, vararg args: Any?): Any? =
            try {
                method.invoke(target, *args)
            } catch (error: InvocationTargetException) {
                throw error.cause ?: error
            }

        /** Calls the [constructor] with the [args], with the error it throws. */
        private fun construct(constructor: Constructor<*>, args: Array<Any?>): Any =
            try {
                // Kotlin hides a constructor that takes an unsigned number
                constructor.isAccessible = true
                constructor.newInstance(*args)
            } catch (error: InvocationTargetException) {
                throw error.cause ?: error
            }
    }
}
