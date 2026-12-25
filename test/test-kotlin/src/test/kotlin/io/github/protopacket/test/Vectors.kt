package io.github.protopacket.test

import io.github.protopacket.DecodeException
import io.github.protopacket.Packet
import io.github.protopacket.json.JsonReader
import java.lang.invoke.MethodHandle
import java.lang.invoke.MethodHandles
import java.lang.invoke.MethodType
import java.nio.file.Files
import java.nio.file.Path
import java.util.HexFormat
import java.util.Locale

/** The hex text of bytes. */
val HEX: HexFormat = HexFormat.of()

/** The Kotlin names of the types the schema renames, by their schema names. */
private val RENAMES: Map<String, String> = mapOf("renames.NodeRef" to "renames.NodeLink")

/** Gets the generated class of the type with the schema [name]. */
fun typeOf(name: String): Class<*> = Class.forName(RENAMES.getOrDefault(name, name))

/** A test vector: a value of the [type], as its [json] text and the [hex] text of its encoding. */
data class Vector(val type: String, val json: String, val hex: String) {

    /** Gets the encoding. */
    fun bytes(): ByteArray = HEX.parseHex(this.hex)

    override fun toString(): String = "${this.type} ${this.hex}"
}

/** Reads every vector of every language, in the order of the file. */
fun allVectors(): List<Vector> =
    Files.readAllLines(Path.of(System.getProperty("vectors"))).map { line: String ->
        val reader = JsonReader(line)
        var type: String? = null
        var json: String? = null
        var hex: String? = null
        reader.beginObject()
        while (reader.hasNext()) {
            when (reader.nextName()) {
                "type" -> type = reader.nextString()
                "json" -> json = reader.nextString()
                "hex" -> hex = reader.nextString()
                else -> reader.skipValue()
            }
        }
        reader.endObject()
        reader.end()
        Vector(checkNotNull(type), checkNotNull(json), checkNotNull(hex))
    }

/** An invalid test vector: the [hex] text of bytes the [type] rejects, with the [error] name. */
data class InvalidVector(val type: String, val hex: String, val error: String) {

    /** Gets the bytes. */
    fun bytes(): ByteArray = HEX.parseHex(this.hex)

    /** Gets the reason of the error, whose name is in the Rust style. (ex: `InvalidFloat`) */
    fun reason(): DecodeException.Reason =
        DecodeException.Reason.valueOf(
            this.error.replace(Regex("([a-z])([A-Z])"), "$1_$2").uppercase(Locale.ROOT)
        )

    override fun toString(): String = "${this.type} ${this.hex}"
}

/** Reads every invalid vector, in the order of the file. */
fun invalidVectors(): List<InvalidVector> =
    Files.readAllLines(Path.of(System.getProperty("invalidVectors"))).map { line: String ->
        val reader = JsonReader(line)
        var type: String? = null
        var hex: String? = null
        var error: String? = null
        reader.beginObject()
        while (reader.hasNext()) {
            when (reader.nextName()) {
                "type" -> type = reader.nextString()
                "hex" -> hex = reader.nextString()
                "error" -> error = reader.nextString()
                else -> reader.skipValue()
            }
        }
        reader.endObject()
        reader.end()
        InvalidVector(checkNotNull(type), checkNotNull(hex), checkNotNull(error))
    }

/**
 * A JSON test vector: a [json] text of the [type], and the [hex] it reads to, or none if it isn't
 * read.
 *
 * Without a text, the [hex] is of a value that has no JSON.
 */
data class JsonVector(val type: String, val json: String?, val hex: String?) {

    override fun toString(): String = "${this.type} ${this.json ?: this.hex}"
}

/** Reads every JSON vector, in the order of the file. */
fun jsonVectors(): List<JsonVector> =
    Files.readAllLines(Path.of(System.getProperty("jsonVectors"))).map { line: String ->
        val reader = JsonReader(line)
        var type: String? = null
        var json: String? = null
        var hex: String? = null
        reader.beginObject()
        while (reader.hasNext()) {
            when (reader.nextName()) {
                "type" -> type = reader.nextString()
                "json" -> json = reader.nextString()
                "hex" -> hex = reader.nextString()
                else -> reader.skipValue()
            }
        }
        reader.endObject()
        reader.end()
        JsonVector(checkNotNull(type), json, hex)
    }

/**
 * The static functions of the generated type with the full [name], which is its schema name.
 *
 * They are found the way Java finds them, so the test also checks the generated code works from
 * Java.
 */
class Functions(name: String) {

    /** The static `decode(byte[])`. */
    private val decode: MethodHandle

    /** The static `fromJson(String)`. */
    private val fromJson: MethodHandle

    init {
        val type: Class<*> = typeOf(name)
        val lookup: MethodHandles.Lookup = MethodHandles.publicLookup()
        this.decode =
            lookup.findStatic(type, "decode", MethodType.methodType(type, ByteArray::class.java))
        this.fromJson =
            lookup.findStatic(type, "fromJson", MethodType.methodType(type, String::class.java))
    }

    /** Decodes a value from the [bytes]. */
    fun decode(bytes: ByteArray): Packet = this.decode.invoke(bytes) as Packet

    /** Reads a value from its [json] text. */
    fun fromJson(json: String): Packet = this.fromJson.invoke(json) as Packet
}
