package io.github.protopacket.unsigned

import io.github.protopacket.types.LongList

/**
 * An immutable list of `ULong` values, which are stored without boxing.
 * - The [bits] are the values as the signed type of their size.
 */
public class ULongList private constructor(internal val bits: LongList) :
    AbstractList<ULong>(), RandomAccess {
    override val size: Int
        get() = this.bits.size

    override fun get(index: Int): ULong = this.bits.getLong(index).toULong()

    /** Gets the value at the [index] without boxing it. */
    public fun getULong(index: Int): ULong = this.bits.getLong(index).toULong()

    override fun equals(other: Any?): Boolean =
        if (other is ULongList) this.bits == other.bits else super.equals(other)

    override fun hashCode(): Int = this.bits.hashCode()

    public companion object {
        /** Creates a new list of the [values]. */
        @JvmStatic
        public fun copyOf(values: Collection<ULong>): ULongList {
            if (values is ULongList) {
                return values
            }
            val bits: LongArray = LongArray(values.size)
            var index: Int = 0
            for (value in values) {
                bits[index++] = value.toLong()
            }
            return ULongList(LongList.wrap(bits))
        }

        /** Creates a new list of the values that are stored as the [bits]. */
        internal fun ofBits(bits: LongList): ULongList = ULongList(bits)
    }
}
