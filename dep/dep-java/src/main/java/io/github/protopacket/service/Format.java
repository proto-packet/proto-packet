package io.github.protopacket.service;

import java.util.Optional;

/** The format of the request and the response of a call. Binary is the default. */
public enum Format {

    /** The binary encoding. */
    BINARY("binary", "application/octet-stream"),

    /** JSON. */
    JSON("json", "application/json");

    /** The name. */
    private final String formatName;

    /** The media type. */
    private final String mediaType;

    Format(String formatName, String mediaType) {
        this.formatName = formatName;
        this.mediaType = mediaType;
    }

    //
    // Names
    //

    /**
     * Gets the format with a name. (ex: {@code json})
     *
     * @param name the name
     * @return the format, or empty if no format has the name
     */
    public static Optional<Format> fromName(String name) {
        for (Format format : values()) {
            if (format.formatName.equals(name)) {
                return Optional.of(format);
            }
        }
        return Optional.empty();
    }

    /**
     * Gets the format with a media type. (ex: {@code application/json; charset=utf-8})
     *
     * <p>The parameters of the media type are ignored, and so is its case.
     *
     * @param mediaType the media type
     * @return the format, or empty if no format has the media type
     */
    public static Optional<Format> fromMediaType(String mediaType) {
        int end = mediaType.indexOf(';');
        String essence = trim(end < 0 ? mediaType : mediaType.substring(0, end));
        for (Format format : values()) {
            if (equalsIgnoreAsciiCase(format.mediaType, essence)) {
                return Optional.of(format);
            }
        }
        return Optional.empty();
    }

    /**
     * Gets the name, which the {@code fmt} parameter of an HTTP call has. (ex: {@code json})
     *
     * @return the name
     */
    public String formatName() {
        return this.formatName;
    }

    /**
     * Gets the media type. (ex: {@code application/json})
     *
     * @return the media type
     */
    public String mediaType() {
        return this.mediaType;
    }

    //
    // Support
    //

    /**
     * Gets the text without the Unicode whitespace at its start and its end, like Rust's {@code
     * trim}.
     *
     * @param text the text
     * @return the trimmed text
     */
    private static String trim(String text) {
        int start = 0;
        int end = text.length();
        while (start < end && isWhitespace(text.charAt(start))) {
            start++;
        }
        while (end > start && isWhitespace(text.charAt(end - 1))) {
            end--;
        }
        return text.substring(start, end);
    }

    /**
     * Checks if a character has the Unicode {@code White_Space} property.
     *
     * @param c the character
     * @return whether it is whitespace
     */
    private static boolean isWhitespace(char c) {
        return switch (c) {
            case '\t',
                    '\n',
                    0x0B,
                    '\f',
                    '\r',
                    ' ',
                    0x85,
                    0xA0,
                    0x1680,
                    0x2028,
                    0x2029,
                    0x202F,
                    0x205F,
                    0x3000 ->
                    true;
            default -> c >= 0x2000 && c <= 0x200A;
        };
    }

    /**
     * Checks if a lowercase ASCII text equals a text, when the case of its ASCII letters is
     * ignored.
     *
     * @param lower the lowercase ASCII text
     * @param text the text
     * @return whether they are equal
     */
    private static boolean equalsIgnoreAsciiCase(String lower, String text) {
        if (lower.length() != text.length()) {
            return false;
        }
        for (int index = 0; index < text.length(); index++) {
            char c = text.charAt(index);
            if (c >= 'A' && c <= 'Z') {
                c = (char) (c + ('a' - 'A'));
            }
            if (c != lower.charAt(index)) {
                return false;
            }
        }
        return true;
    }
}
