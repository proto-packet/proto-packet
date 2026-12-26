package io.github.protopacket.unsigned

import io.github.protopacket.codec.Codec
import io.github.protopacket.codec.Lists
import io.github.protopacket.codec.Scalars
import io.github.protopacket.types.IntList
import io.github.protopacket.types.LongList
import io.github.protopacket.types.ShortList

/** The codecs of the unsigned types of Kotlin, which aren't an API. */
public object Unsigned {
    /** The codec of a `u8`. */
    @JvmField public val U8: Codec<UByte> = MappedCodec(Scalars.U8, UByte::toByte, Byte::toUByte)

    /** The codec of a `u16`. */
    @JvmField
    public val U16: Codec<UShort> = MappedCodec(Scalars.U16, UShort::toShort, Short::toUShort)

    /** The codec of a `u32`. */
    @JvmField public val U32: Codec<UInt> = MappedCodec(Scalars.U32, UInt::toInt, Int::toUInt)

    /** The codec of a `u64`. */
    @JvmField public val U64: Codec<ULong> = MappedCodec(Scalars.U64, ULong::toLong, Long::toULong)

    /** The codec of a list of `u16` values. */
    @JvmField public val U16_LIST: Codec<UShortList> = mapShorts(Lists.U16_LIST)

    /** The codec of a list of `u32` values. */
    @JvmField public val U32_LIST: Codec<UIntList> = mapInts(Lists.U32_LIST)

    /** The codec of a list of `u64` values. */
    @JvmField public val U64_LIST: Codec<ULongList> = mapLongs(Lists.U64_LIST)

    /** Creates the codec of an array of `u16` values with the [length]. */
    @JvmStatic public fun u16List(length: Int): Codec<UShortList> = mapShorts(Lists.u16List(length))

    /** Creates the codec of an array of `u32` values with the [length]. */
    @JvmStatic public fun u32List(length: Int): Codec<UIntList> = mapInts(Lists.u32List(length))

    /** Creates the codec of an array of `u64` values with the [length]. */
    @JvmStatic public fun u64List(length: Int): Codec<ULongList> = mapLongs(Lists.u64List(length))

    /** Maps the [codec] of the bits of a list of `u16` values. */
    private fun mapShorts(codec: Codec<ShortList>): Codec<UShortList> =
        MappedCodec(codec, UShortList::bits, UShortList::ofBits)

    /** Maps the [codec] of the bits of a list of `u32` values. */
    private fun mapInts(codec: Codec<IntList>): Codec<UIntList> =
        MappedCodec(codec, UIntList::bits, UIntList::ofBits)

    /** Maps the [codec] of the bits of a list of `u64` values. */
    private fun mapLongs(codec: Codec<LongList>): Codec<ULongList> =
        MappedCodec(codec, ULongList::bits, ULongList::ofBits)
}
