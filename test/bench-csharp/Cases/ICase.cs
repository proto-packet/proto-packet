using System.Buffers;

namespace ProtoPacket.Bench.Cases;

/// <summary>
/// A dataset in a flavour of the schema, with each thing that is timed on it.
/// </summary>
/// <remarks>
/// Each function works on one whole value of the dataset. (ex: the whole log)
/// </remarks>
internal interface ICase
{
    /// <summary>
    /// Gets the name of the case, which is the dataset and the flavour. (ex: <c>small (message)</c>)
    /// </summary>
    string Name { get; }

    /// <summary>
    /// Gets the number of encoded bytes.
    /// </summary>
    int Size { get; }

    /// <summary>
    /// Gets the number of bytes of the UTF-8 JSON text.
    /// </summary>
    int JsonSize { get; }

    /// <summary>
    /// Encodes the native value, which is already built, to the <paramref name="buffer"/>.
    /// </summary>
    void Encode(ArrayBufferWriter<byte> buffer);

    /// <summary>
    /// Decodes the bytes to a native value.
    /// </summary>
    object Decode();

    /// <summary>
    /// Validates the bytes, without reading the values.
    /// </summary>
    void Validate();

    /// <summary>
    /// Validates the bytes, and then reads every field of a ref into a checksum.
    /// </summary>
    ulong ReadAll();

    /// <summary>
    /// Reads every field of a ref into a checksum, with no validation.
    /// </summary>
    ulong ReadAllTrusted();

    /// <summary>
    /// Reads one field of a late element of a ref, with no validation.
    /// </summary>
    ulong ReadOne();

    /// <summary>
    /// Builds the native value from the data of the program, and encodes it to the <paramref name="buffer"/>.
    /// </summary>
    void BuildNative(ArrayBufferWriter<byte> buffer);

    /// <summary>
    /// Encodes the data of the program to the <paramref name="buffer"/> with the generated builder, with no native value.
    /// </summary>
    void Build(ArrayBufferWriter<byte> buffer);

    /// <summary>
    /// Writes the JSON text of the native value.
    /// </summary>
    string ToJson();

    /// <summary>
    /// Reads a native value from the UTF-8 JSON text.
    /// </summary>
    object FromJson();

    /// <summary>
    /// Checks that each function gives the values of the data, so a broken one can't post a fast number.
    /// </summary>
    /// <exception cref="System.InvalidOperationException">A function gives a wrong value.</exception>
    void Check();
}
