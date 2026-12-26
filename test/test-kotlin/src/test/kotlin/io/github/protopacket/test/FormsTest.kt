package io.github.protopacket.test

import io.github.protopacket.DecodeException
import io.github.protopacket.Packet
import io.github.protopacket.test.Forms.Companion.call
import java.lang.reflect.Method
import java.lang.reflect.Modifier
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.DynamicTest
import org.junit.jupiter.api.DynamicTest.dynamicTest
import org.junit.jupiter.api.TestFactory

/** Tests the views, refs, bufs, muts and builders of the generated types on the test vectors. */
class FormsTest {

    /**
     * Checks each form of each vector: a ref, a buf and a mut of the bytes, and a builder of the
     * value, have the getters of the value and encode to the bytes.
     */
    @TestFactory
    fun vectors(): List<DynamicTest> =
        allVectors().map { vector: Vector -> dynamicTest(vector.toString()) { check(vector) } }

    /** Checks each form of the [vector]. */
    private fun check(vector: Vector) {
        val forms: Forms = Forms.of(vector.type)
        val bytes: ByteArray = vector.bytes()
        val value: Packet = forms.decode(bytes)
        Forms.assertEncodes(bytes, value)

        val padded: ByteArray = Forms.padded(bytes)
        val ref: Any = forms.ref(padded, 3, 3 + bytes.size)
        checkForm(value, ref, bytes)
        assertEquals(value, call(ref, "decode"))
        checkForm(value, checkNotNull(call(ref, "toBuf")), bytes)

        val copied: ByteArray = bytes.clone()
        val buf: Any = forms.buf(copied)
        copied.fill(0x5A)
        checkForm(value, buf, bytes)
        assertEquals(value, call(buf, "decode"))
        checkForm(value, checkNotNull(call(buf, "asRef")), bytes)
        checkForm(value, forms.bufFrom(value), bytes)
        checkForm(value, forms.bufFrom(ref), bytes)
        checkForm(value, forms.bufFrom(buf), bytes)

        val builder: Any = Forms.builder(value)
        assertArrayEquals(bytes, call(builder, "encode") as ByteArray)
        Forms.assertEncodes(bytes, builder)
        checkForm(value, forms.bufFrom(builder), bytes)

        if (forms.mut != null) {
            val mut: Any = forms.mut(padded, 3, 3 + bytes.size)
            checkForm(value, mut, bytes)
            assertEquals(value, call(mut, "decode"))
        }
    }

    /** Checks that the [form] has the getters of the [value], and encodes to the [bytes]. */
    private fun checkForm(value: Packet, form: Any, bytes: ByteArray) {
        Forms.assertSameValue(value, form, form.javaClass.simpleName)
        assertArrayEquals(bytes, call(form, "encode") as ByteArray)
        assertEquals(bytes.size, call(form, "encodedLength"))
        Forms.assertEncodes(bytes, form)
    }

    /**
     * Checks that a ref, a buf and a mut accept exactly the changes of each vector the native type
     * decodes: every flipped bit, every shorter prefix and one appended `0` byte.
     */
    @TestFactory
    fun oneEncoding(): List<DynamicTest> =
        allVectors().map { vector: Vector ->
            dynamicTest(vector.toString()) {
                val forms: Forms = Forms.of(vector.type)
                for (changed in changes(vector.bytes())) {
                    checkChange(forms, changed)
                }
            }
        }

    /** Checks that the [forms] accept the [changed] bytes iff the native type decodes them. */
    private fun checkChange(forms: Forms, changed: ByteArray) {
        val padded: ByteArray = Forms.padded(changed)
        val decoded: Packet =
            try {
                forms.decode(changed)
            } catch (_: DecodeException) {
                val message: String = HEX.formatHex(changed)
                assertThrows(
                    DecodeException::class.java,
                    { forms.ref(padded, 3, 3 + changed.size) },
                    message,
                )
                assertThrows(DecodeException::class.java, { forms.buf(changed) }, message)
                if (forms.mut != null) {
                    assertThrows(
                        DecodeException::class.java,
                        { forms.mut(padded, 3, 3 + changed.size) },
                        message,
                    )
                }
                return
            }
        checkForm(decoded, forms.ref(padded, 3, 3 + changed.size), changed)
        checkForm(decoded, forms.buf(changed), changed)
        if (forms.mut != null) {
            checkForm(decoded, forms.mut(padded, 3, 3 + changed.size), changed)
        }
    }

    /** Gets every flipped bit, every shorter prefix and one appended `0` byte of the [bytes]. */
    private fun changes(bytes: ByteArray): List<ByteArray> {
        val changes: MutableList<ByteArray> = ArrayList()
        for (offset in bytes.indices) {
            for (bit in 0 until 8) {
                val changed: ByteArray = bytes.clone()
                changed[offset] = (changed[offset].toInt() xor (1 shl bit)).toByte()
                changes.add(changed)
            }
            changes.add(bytes.copyOf(offset))
        }
        changes.add(bytes.copyOf(bytes.size + 1))
        return changes
    }

    /**
     * Checks each setter of a buf and a mut: for each pair of vectors of a type, each field of the
     * first is set to the field of the second, or cleared if it is absent, as a copy of the native
     * value is.
     */
    @TestFactory
    fun setters(): List<DynamicTest> =
        allVectors()
            .groupBy { vector: Vector -> vector.type }
            .map { (type, vectors) ->
                dynamicTest(type) {
                    val forms: Forms = Forms.of(type)
                    for (first in vectors) {
                        for (second in vectors) {
                            checkSetters(forms, first, second)
                        }
                    }
                }
            }

    /** Sets each field of the [first] vector to the field of the [second]. */
    private fun checkSetters(forms: Forms, first: Vector, second: Vector) {
        val value: Packet = forms.decode(second.bytes())
        if (Forms.isCase(value.javaClass)) {
            checkCaseSetter(forms, first, value)
            return
        }
        for (setter in forms.buf.methods) {
            if (
                !Forms.nameOf(setter).startsWith("set") ||
                    setter.parameterCount != 1 ||
                    Modifier.isStatic(setter.modifiers)
            ) {
                continue
            }
            val name: String = setter.parameters[0].name
            val field: Any? = Forms.property(value, name)
            val expected: Packet = copy(forms.decode(first.bytes()), name, field)
            val buf: Any = forms.buf(first.bytes())
            val padded: ByteArray = Forms.padded(first.bytes())
            val mutSetter: Method? = forms.mut?.methods?.find { it.name == setter.name }
            Forms.invoke(setter, buf, field)
            val message = "$first ${setter.name} $second"
            val bytes: ByteArray = expected.encode()
            assertArrayEquals(bytes, call(buf, "encode") as ByteArray, message)
            checkForm(expected, buf, bytes)
            if (mutSetter != null) {
                val mut: Any = forms.mut(padded, 3, padded.size - 2)
                Forms.invoke(mutSetter, mut, field)
                checkForm(expected, mut, bytes)
                assertArrayEquals(Forms.padded(bytes), padded, message)
            }
        }
    }

    /** Copies the native [value], with the field with the property [name] set to the [field]. */
    private fun copy(value: Packet, name: String, field: Any?): Packet {
        val copy: Method =
            value.javaClass.methods.single {
                Forms.nameOf(it) == "copy" && !it.isSynthetic
            }
        val args: Array<Any?> =
            copy.parameters
                .map { param ->
                    if (param.name == name) field else Forms.property(value, param.name)
                }
                .toTypedArray()
        return Forms.invoke(copy, value, *args) as Packet
    }

    /** Sets a buf of the [first] vector to the case of the [value]. */
    private fun checkCaseSetter(forms: Forms, first: Vector, value: Packet) {
        val name: String = value.javaClass.simpleName
        if (name == "Unrecognized") {
            return
        }
        val setter: Method =
            forms.buf.methods.single {
                Forms.nameOf(it) == "set" + name.trimEnd('_')
            }
        val buf: Any = forms.buf(first.bytes())
        if (setter.parameterCount == 0) {
            Forms.invoke(setter, buf)
        } else {
            Forms.invoke(setter, buf, Forms.property(value, "value"))
        }
        checkForm(value, buf, value.encode())
    }
}
