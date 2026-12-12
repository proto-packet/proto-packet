using System;

namespace ProtoPacket;

/// <summary>
/// The error of a value that can't be decoded or encoded, with its reason.
/// </summary>
public sealed class PacketException : Exception
{
    /// <summary>
    /// Creates a new exception of no particular reason.
    /// </summary>
    public PacketException()
        : this(PacketError.InvalidJson, "the value can't be decoded or encoded")
    {
    }

    /// <summary>
    /// Creates a new exception with the <paramref name="message"/>.
    /// </summary>
    public PacketException(string message)
        : this(PacketError.InvalidJson, message)
    {
    }

    /// <summary>
    /// Creates a new exception of invalid JSON, with a message and the exception that caused it.
    /// </summary>
    public PacketException(string message, Exception innerException)
        : this(PacketError.InvalidJson, message, innerException)
    {
    }

    /// <summary>
    /// Creates a new exception with the <paramref name="reason"/>.
    /// </summary>
    public PacketException(PacketError reason)
        : this(reason, Describe(reason))
    {
    }

    /// <summary>
    /// Creates a new exception with a reason and a message.
    /// </summary>
    public PacketException(PacketError reason, string message)
        : base(message)
    {
        Reason = reason;
    }

    /// <summary>
    /// Creates a new exception with a reason, a message and the exception that caused it.
    /// </summary>
    public PacketException(PacketError reason, string message, Exception innerException)
        : base(message, innerException)
    {
        Reason = reason;
    }

    /// <summary>
    /// Gets the reason.
    /// </summary>
    public PacketError Reason { get; }

    /// <summary>
    /// Creates the exception of bytes that end before a value of the expected length.
    /// </summary>
    public static PacketException TooShort(int expected, int actual)
    {
        return new PacketException(
            PacketError.TooShort, $"expected {expected} bytes, got {actual}");
    }

    /// <summary>
    /// Creates the exception of bytes that go on after a value of the expected length.
    /// </summary>
    public static PacketException TooLong(int expected, int actual)
    {
        return new PacketException(
            PacketError.TooLong, $"expected {expected} bytes, got {actual}");
    }

    /// <summary>
    /// Creates the exception of JSON text that isn't a value of the type.
    /// </summary>
    public static PacketException Json(string message)
    {
        return new PacketException(PacketError.InvalidJson, message);
    }

    /// <summary>
    /// Gets the message of the <paramref name="reason"/>.
    /// </summary>
    private static string Describe(PacketError reason)
    {
        return reason switch
        {
            PacketError.TooShort => "the bytes end before the value",
            PacketError.TooLong => "the bytes go on after the value",
            PacketError.TooLarge => "a value is too large",
            PacketError.InvalidBitPadding => "a bit that isn't used is 1",
            PacketError.InvalidEnd => "an end is out of order or out of range",
            PacketError.InvalidUtf8 => "a string isn't valid UTF-8",
            PacketError.InvalidChar => "a char isn't a Unicode scalar value",
            PacketError.InvalidFloat => "a float is -0.0 or a NaN with other bits",
            PacketError.InvalidTimeOfDay => "a timeofday is a day or more",
            PacketError.InvalidFixed => "a fixed has more digits than its precision",
            PacketError.InvalidBigInt => "a bigint has more bytes than the fewest",
            PacketError.InvalidOptional => "an optional value is invalid",
            PacketError.InvalidBool => "a bool isn't 0 or 1",
            PacketError.InvalidList => "a list is invalid",
            PacketError.InvalidMap => "a map is invalid",
            PacketError.InvalidSet => "a set isn't strictly increasing",
            PacketError.InvalidMessage => "a message is invalid",
            PacketError.InvalidEnum => "an enum has the tag number 0",
            PacketError.InvalidVariant => "a variant is invalid",
            PacketError.InvalidArray => "an array doesn't have the length of its type",
            PacketError.NestedTooDeep => "a value nests more than 64 levels",
            PacketError.InvalidJson => "the JSON text isn't a value of the type",
            _ => "the value can't be decoded or encoded",
        };
    }
}
