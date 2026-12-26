package io.github.protopacket.unsigned

import io.github.protopacket.types.IntList

/**
 * An immutable list of `UInt` values, which are stored without boxing.
 * - The [bits] are the values as the signed type of their size.
 */
public class UIntList private constructor(internal val bits: IntList) :
    AbstractList<UInt>(), RandomAccess {
    override val size: Int
        get() = this.bits.size

    override fun get(index: Int): UInt = this.bits.getInt(index).toUInt()

    /** Gets the value at the [index] without boxing it. */
    public fun getUInt(index: Int): UInt = this.bits.getInt(index).toUInt()

    override fun equals(other: Any?): Boolean =
        if (other is UIntList) this.bits == other.bits else super.equals(other)

    override fun hashCode(): Int = this.bits.hashCode()

    public companion object {
        /** Creates a new list of the [values]. */
        @JvmStatic
        public fun copyOf(values: Collection<UInt>): UIntList {
            if (values is UIntList) {
                return values
            }
            val bits: IntArray = IntArray(values.size)
            var index: Int = 0
            for (value in values) {
                bits[index++] = value.toInt()
            }
            return UIntList(IntList.wrap(bits))
        }

        /** Creates a new list of the values that are stored as the [bits]. */
        internal fun ofBits(bits: IntList): UIntList = UIntList(bits)
    }
}
