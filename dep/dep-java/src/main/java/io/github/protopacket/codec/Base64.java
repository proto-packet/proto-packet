package io.github.protopacket.codec;

import java.util.Arrays;

/** Strict padded base-64 text, with one text for each array of bytes. */
public final class Base64 {

    /** The value of each ASCII character, or -1 if it isn't a base-64 digit. */
    private static final byte[] VALUES = new byte[128];

    static {
        Arrays.fill(VALUES, (byte) -1);
        String digits = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        for (int index = 0; index < digits.length(); index++) {
            VALUES[digits.charAt(index)] = (byte) index;
        }
    }

    private Base64() {}

    /**
     * Encodes the bytes as padded base-64 text.
     *
     * @param bytes the bytes
     * @return the text
     */
    public static String encode(byte[] bytes) {
        return java.util.Base64.getEncoder().encodeToString(bytes);
    }

    /**
     * Gets the decoded byte length of padded base-64 text without decoding it.
     *
     * @param text the text
     * @return the decoded byte length, or -1 if the length or padding is not valid
     */
    public static int decodedLength(String text) {
        int length = text.length();
        if (length % 4 != 0) {
            return -1;
        }
        int padding = 0;
        if (length > 0 && text.charAt(length - 1) == '=') {
            padding = text.charAt(length - 2) == '=' ? 2 : 1;
        }
        return length / 4 * 3 - padding;
    }

    /**
     * Decodes padded base-64 text, with no line breaks and with each unused bit 0.
     *
     * @param text the text
     * @return the bytes, or {@code null} if the text is not padded base-64 text
     */
    public static byte[] decode(String text) {
        int length = text.length();
        if (length % 4 != 0) {
            return null;
        }
        int padding = 0;
        if (length > 0 && text.charAt(length - 1) == '=') {
            padding = text.charAt(length - 2) == '=' ? 2 : 1;
        }
        byte[] bytes = new byte[length / 4 * 3 - padding];
        int count = 0;
        for (int index = 0; index < length; index += 4) {
            int chunk = 0;
            int digits = index + 4 == length ? 4 - padding : 4;
            for (int digit = 0; digit < 4; digit++) {
                int value = 0;
                if (digit < digits) {
                    char c = text.charAt(index + digit);
                    value = c < 128 ? VALUES[c] : -1;
                    if (value < 0) {
                        return null;
                    }
                }
                chunk = (chunk << 6) | value;
            }
            int used = digits - 1;
            if ((chunk & ((1 << (8 * (3 - used))) - 1)) != 0) {
                return null;
            }
            for (int shift = 16; shift > 16 - 8 * used; shift -= 8) {
                bytes[count++] = (byte) (chunk >> shift);
            }
        }
        return bytes;
    }
}
