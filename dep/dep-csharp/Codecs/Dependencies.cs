using System;

namespace ProtoPacket.Codecs;

/// <summary>
/// The check of the types of other projects that the structs of a project hold.
/// </summary>
public static class Dependencies
{
    /// <summary>
    /// Checks that the values of a type are stored the way the code that holds them expects.
    /// </summary>
    /// <remarks>
    /// The code of a struct has the sizes of the types it holds, so its codec and builder check
    /// them when they are first used.
    /// </remarks>
    /// <typeparam name="T">The type of the dependency.</typeparam>
    /// <typeparam name="TCodec">The codec of the dependency type.</typeparam>
    /// <param name="name">The name of the type in the schema.</param>
    /// <param name="size">The expected size, or <see cref="Codec.VariableSize"/>.</param>
    /// <param name="isNeverZero">Whether an absent value is stored without a presence byte.</param>
    /// <exception cref="TypeLoadException">
    /// The code of the type is from another version of its schema.
    /// </exception>
    public static void Check<T, TCodec>(string name, int size, bool isNeverZero)
        where TCodec : IEncoder<T>
    {
        if (TCodec.Size != size || TCodec.IsNeverZero != isNeverZero)
        {
            throw new TypeLoadException($"`{name}` is from another version of its schema");
        }
    }
}
