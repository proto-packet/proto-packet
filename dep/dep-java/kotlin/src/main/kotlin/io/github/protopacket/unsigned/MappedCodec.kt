package io.github.protopacket.unsigned

import io.github.protopacket.Writer
import io.github.protopacket.codec.Codec
import io.github.protopacket.json.JsonReader
import io.github.protopacket.json.JsonWriter

/**
 * The codec of a type whose values are written as the values of another type.
 * - The [codec] is the one of the other type.
 * - The functions convert a value to the other type and back.
 */
internal class MappedCodec<T : Any, S : Any>(
    private val codec: Codec<S>,
    private val toStored: (T) -> S,
    private val ofStored: (S) -> T,
) : Codec<T> {
    override fun size(): Int = this.codec.size()

    override fun encode(value: T, writer: Writer) {
        this.codec.encode(this.toStored(value), writer)
    }

    override fun encodedLength(value: T): Int = this.codec.encodedLength(this.toStored(value))

    override fun decode(bytes: ByteArray, start: Int, end: Int, levels: Int): T =
        this.ofStored(this.codec.decode(bytes, start, end, levels))

    override fun validate(bytes: ByteArray, start: Int, end: Int, levels: Int) {
        this.codec.validate(bytes, start, end, levels)
    }

    override fun compare(a: T, b: T): Int = this.codec.compare(this.toStored(a), this.toStored(b))

    override fun equal(a: T, b: T): Boolean = this.codec.equal(this.toStored(a), this.toStored(b))

    override fun hash(value: T): Int = this.codec.hash(this.toStored(value))

    override fun format(value: T, text: StringBuilder) {
        this.codec.format(this.toStored(value), text)
    }

    override fun writeJson(value: T, writer: JsonWriter) {
        this.codec.writeJson(this.toStored(value), writer)
    }

    override fun readJson(reader: JsonReader): T = this.ofStored(this.codec.readJson(reader))

    override fun isTextKey(): Boolean = this.codec.isTextKey

    override fun toKey(value: T): String = this.codec.toKey(this.toStored(value))

    override fun fromKey(key: String, reader: JsonReader): T =
        this.ofStored(this.codec.fromKey(key, reader))
}
