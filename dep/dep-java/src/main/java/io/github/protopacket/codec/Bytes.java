package io.github.protopacket.codec;

import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.nio.ByteOrder;

/**
 * The functions that get and set the integers in an array of bytes.
 *
 * <p>Android 12 and older have no {@link VarHandle} of an array, so the bytes are put together one
 * by one there.
 */
public final class Bytes {

    /** Whether the platform has a {@link VarHandle} of an array of bytes. */
    private static final boolean HAS_HANDLES = hasHandles();

    private Bytes() {}

    /**
     * Checks if the platform has a {@link VarHandle} of an array of bytes.
     *
     * @return whether it has one
     */
    private static boolean hasHandles() {
        try {
            MethodHandles.class.getMethod("byteArrayViewVarHandle", Class.class, ByteOrder.class);
            return true;
        } catch (NoSuchMethodException error) {
            return false;
        }
    }

    //
    // Get
    //

    /**
     * Gets 2 little-endian bytes.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the value
     */
    public static short getShort(byte[] bytes, int offset) {
        if (HAS_HANDLES) {
            return Handles.getShort(bytes, offset);
        }
        return (short) (bytes[offset] & 0xFF | bytes[offset + 1] << 8);
    }

    /**
     * Gets 4 little-endian bytes.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the value
     */
    public static int getInt(byte[] bytes, int offset) {
        if (HAS_HANDLES) {
            return Handles.getInt(bytes, offset);
        }
        return bytes[offset] & 0xFF
                | (bytes[offset + 1] & 0xFF) << 8
                | (bytes[offset + 2] & 0xFF) << 16
                | bytes[offset + 3] << 24;
    }

    /**
     * Gets 8 little-endian bytes.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the value
     */
    public static long getLong(byte[] bytes, int offset) {
        if (HAS_HANDLES) {
            return Handles.getLong(bytes, offset);
        }
        return getInt(bytes, offset) & 0xFFFF_FFFFL | (long) getInt(bytes, offset + 4) << 32;
    }

    /**
     * Gets 8 big-endian bytes.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @return the value
     */
    public static long getBigLong(byte[] bytes, int offset) {
        if (HAS_HANDLES) {
            return Handles.getBigLong(bytes, offset);
        }
        return Long.reverseBytes(getLong(bytes, offset));
    }

    //
    // Set
    //

    /**
     * Sets 2 little-endian bytes.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @param value the value, of which the low 16 bits are set
     */
    public static void setShort(byte[] bytes, int offset, int value) {
        if (HAS_HANDLES) {
            Handles.setShort(bytes, offset, value);
        } else {
            bytes[offset] = (byte) value;
            bytes[offset + 1] = (byte) (value >> 8);
        }
    }

    /**
     * Sets 4 little-endian bytes.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @param value the value
     */
    public static void setInt(byte[] bytes, int offset, int value) {
        if (HAS_HANDLES) {
            Handles.setInt(bytes, offset, value);
        } else {
            bytes[offset] = (byte) value;
            bytes[offset + 1] = (byte) (value >> 8);
            bytes[offset + 2] = (byte) (value >> 16);
            bytes[offset + 3] = (byte) (value >> 24);
        }
    }

    /**
     * Sets 8 little-endian bytes.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @param value the value
     */
    public static void setLong(byte[] bytes, int offset, long value) {
        if (HAS_HANDLES) {
            Handles.setLong(bytes, offset, value);
        } else {
            setInt(bytes, offset, (int) value);
            setInt(bytes, offset + 4, (int) (value >> 32));
        }
    }

    /**
     * Sets 8 big-endian bytes.
     *
     * @param bytes the bytes
     * @param offset the offset
     * @param value the value
     */
    public static void setBigLong(byte[] bytes, int offset, long value) {
        if (HAS_HANDLES) {
            Handles.setBigLong(bytes, offset, value);
        } else {
            setLong(bytes, offset, Long.reverseBytes(value));
        }
    }

    /**
     * The views of an array of bytes, in a class that is only loaded where they exist.
     *
     * <p>Every call of a view is in this class, since Android 8 rejects a class with such a call.
     */
    private static final class Handles {

        /** The little-endian view of 2 bytes. */
        private static final VarHandle SHORT =
                MethodHandles.byteArrayViewVarHandle(short[].class, ByteOrder.LITTLE_ENDIAN);

        /** The little-endian view of 4 bytes. */
        private static final VarHandle INT =
                MethodHandles.byteArrayViewVarHandle(int[].class, ByteOrder.LITTLE_ENDIAN);

        /** The little-endian view of 8 bytes. */
        private static final VarHandle LONG =
                MethodHandles.byteArrayViewVarHandle(long[].class, ByteOrder.LITTLE_ENDIAN);

        /** The big-endian view of 8 bytes. */
        private static final VarHandle BIG_LONG =
                MethodHandles.byteArrayViewVarHandle(long[].class, ByteOrder.BIG_ENDIAN);

        private Handles() {}

        /** Gets 2 little-endian bytes. */
        static short getShort(byte[] bytes, int offset) {
            return (short) SHORT.get(bytes, offset);
        }

        /** Gets 4 little-endian bytes. */
        static int getInt(byte[] bytes, int offset) {
            return (int) INT.get(bytes, offset);
        }

        /** Gets 8 little-endian bytes. */
        static long getLong(byte[] bytes, int offset) {
            return (long) LONG.get(bytes, offset);
        }

        /** Gets 8 big-endian bytes. */
        static long getBigLong(byte[] bytes, int offset) {
            return (long) BIG_LONG.get(bytes, offset);
        }

        /** Sets 2 little-endian bytes. */
        static void setShort(byte[] bytes, int offset, int value) {
            SHORT.set(bytes, offset, (short) value);
        }

        /** Sets 4 little-endian bytes. */
        static void setInt(byte[] bytes, int offset, int value) {
            INT.set(bytes, offset, value);
        }

        /** Sets 8 little-endian bytes. */
        static void setLong(byte[] bytes, int offset, long value) {
            LONG.set(bytes, offset, value);
        }

        /** Sets 8 big-endian bytes. */
        static void setBigLong(byte[] bytes, int offset, long value) {
            BIG_LONG.set(bytes, offset, value);
        }
    }
}
