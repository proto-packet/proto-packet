package io.github.protopacket.codec;

/** The functions of strings, which are ordered by their UTF-8 bytes. */
public final class Strings {

    private Strings() {}

    /**
     * Compares two strings by their code points, which is the order of their UTF-8 bytes.
     *
     * @param a the first string
     * @param b the second string
     * @return the order of {@code a} to {@code b}
     */
    public static int compare(String a, String b) {
        int length = Math.min(a.length(), b.length());
        for (int index = 0; index < length; index++) {
            char x = a.charAt(index);
            char y = b.charAt(index);
            if (x != y) {
                return Integer.compare(order(x), order(y));
            }
        }
        return Integer.compare(a.length(), b.length());
    }

    /**
     * Gets the order of a UTF-16 unit, with the surrogates after every other unit.
     *
     * @param c the unit
     * @return the order
     */
    private static int order(char c) {
        if (c < 0xD800) {
            return c;
        }
        return c < 0xE000 ? c + 0x2000 : c - 0x800;
    }
}
