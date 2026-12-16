package io.github.protopacket.codec;

/** The check of the types of other projects that the structs of a project hold. */
public final class Dependencies {

    private Dependencies() {}

    /**
     * Checks that the values of a type are stored the way the code that holds them expects.
     *
     * <p>The code of a struct has the sizes of the types it holds, so its classes check them when
     * they are loaded.
     *
     * @param name the name of the type in the schema
     * @param codec the codec of the type
     * @param size the expected size, or {@link Codec#VARIABLE}
     * @param absence how an absent value is expected to be stored
     * @throws LinkageError if the code of the type is from another version of its schema
     */
    public static void check(String name, Codec<?> codec, int size, Codec.Absence absence) {
        if (codec.size() != size || codec.absence() != absence) {
            throw new LinkageError("`" + name + "` is from another version of its schema");
        }
    }
}
