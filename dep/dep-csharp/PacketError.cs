namespace ProtoPacket;

/// <summary>
/// The reason a value can't be decoded or encoded.
/// </summary>
public enum PacketError
{
    /// <summary>
    /// The bytes end before the value does.
    /// </summary>
    TooShort,

    /// <summary>
    /// The bytes go on after a fixed-size value.
    /// </summary>
    TooLong,

    /// <summary>
    /// A value is larger than the format allows.
    /// </summary>
    TooLarge,

    /// <summary>
    /// A bit that isn't used is 1.
    /// </summary>
    InvalidBitPadding,

    /// <summary>
    /// An end is before the start of its value, or past the end of the bytes.
    /// </summary>
    InvalidEnd,

    /// <summary>
    /// A string isn't valid UTF-8, or valid UTF-16 when it is encoded.
    /// </summary>
    InvalidUtf8,

    /// <summary>
    /// A <c>char</c> is a surrogate or more than <c>0x10FFFF</c>.
    /// </summary>
    InvalidChar,

    /// <summary>
    /// A float is <c>-0.0</c>, or is a NaN with other bits than the one NaN.
    /// </summary>
    InvalidFloat,

    /// <summary>
    /// A <c>timeofday</c> is a day or more.
    /// </summary>
    InvalidTimeOfDay,

    /// <summary>
    /// A <c>fixed&lt;P, S&gt;</c> has more than <c>P</c> digits.
    /// </summary>
    InvalidFixed,

    /// <summary>
    /// A <c>bigint</c> has more bytes than the fewest bytes of its integer.
    /// </summary>
    InvalidBigInt,

    /// <summary>
    /// The presence of an optional value is not 0 or 1, or an absent value has bytes.
    /// </summary>
    InvalidOptional,

    /// <summary>
    /// A <c>bool</c> is a byte other than 0 or 1.
    /// </summary>
    InvalidBool,

    /// <summary>
    /// A list has a count of 0, or a length that isn't a multiple of its element size.
    /// </summary>
    InvalidList,

    /// <summary>
    /// A map has keys that aren't strictly increasing, or keys that don't end within it.
    /// </summary>
    InvalidMap,

    /// <summary>
    /// A set has elements that aren't strictly increasing.
    /// </summary>
    InvalidSet,

    /// <summary>
    /// A message has bytes but no fields, a tag out of order, or a field it can't hold twice.
    /// </summary>
    InvalidMessage,

    /// <summary>
    /// An enum has the tag number 0.
    /// </summary>
    InvalidEnum,

    /// <summary>
    /// A variant has the tag number 0, or a case without a value has bytes.
    /// </summary>
    InvalidVariant,

    /// <summary>
    /// An array doesn't have the length of its type.
    /// </summary>
    InvalidArray,

    /// <summary>
    /// A value nests more than 64 levels of structs, messages and variants.
    /// </summary>
    NestedTooDeep,

    /// <summary>
    /// The JSON text isn't a value of the type.
    /// </summary>
    InvalidJson,
}
