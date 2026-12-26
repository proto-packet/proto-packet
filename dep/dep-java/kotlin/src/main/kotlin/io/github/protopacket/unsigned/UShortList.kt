package io.github.protopacket.unsigned

import io.github.protopacket.types.ShortList

/**
 * An immutable list of `UShort` values, which are stored without boxing.
 * - The [bits] are the values as the signed type of their size.
 */
public class UShortList private constructor(internal val bits: ShortList) :
    AbstractList<UShort>(), RandomAccess {
    override val size: Int
        get() = this.bits.size

    override fun get(index: Int): UShort = this.bits.getShort(index).toUShort()

    /** Gets the value at the [index] without boxing it. */
    public fun getUShort(index: Int): UShort = this.bits.getShort(index).toUShort()

    override fun equals(other: Any?): Boolean =
        if (other is UShortList) this.bits == other.bits else super.equals(other)

    override fun hashCode(): Int = this.bits.hashCode()

    public companion object {
        /** Creates a new list of the [values]. */
        @JvmStatic
        public fun copyOf(values: Collection<UShort>): UShortList {
            if (values is UShortList) {
                return values
            }
            val bits: ShortArray = ShortArray(values.size)
            var index: Int = 0
            for (value in values) {
                bits[index++] = value.toShort()
            }
            return UShortList(ShortList.wrap(bits))
        }

        /** Creates a new list of the values that are stored as the [bits]. */
        internal fun ofBits(bits: ShortList): UShortList = UShortList(bits)
    }
}
