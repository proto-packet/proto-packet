namespace ProtoPacket.Codecs;

/// <summary>
/// The length of an array of more than one digit: its high digits, and then its last digit.
/// </summary>
/// <remarks>
/// <c>Digits&lt;Digit1, Digit2&gt;</c> is 12.
/// </remarks>
public readonly struct Digits<THigh, TLow> : IArrayLength
    where THigh : IArrayLength
    where TLow : IArrayLength
{
    /// <inheritdoc/>
    public static int Length => THigh.Length * 10 + TLow.Length;
}

/// <summary>
/// The digit 0 of the length of an array.
/// </summary>
public readonly struct Digit0 : IArrayLength
{
    /// <inheritdoc/>
    public static int Length => 0;
}

/// <summary>
/// The digit 1 of the length of an array.
/// </summary>
public readonly struct Digit1 : IArrayLength
{
    /// <inheritdoc/>
    public static int Length => 1;
}

/// <summary>
/// The digit 2 of the length of an array.
/// </summary>
public readonly struct Digit2 : IArrayLength
{
    /// <inheritdoc/>
    public static int Length => 2;
}

/// <summary>
/// The digit 3 of the length of an array.
/// </summary>
public readonly struct Digit3 : IArrayLength
{
    /// <inheritdoc/>
    public static int Length => 3;
}

/// <summary>
/// The digit 4 of the length of an array.
/// </summary>
public readonly struct Digit4 : IArrayLength
{
    /// <inheritdoc/>
    public static int Length => 4;
}

/// <summary>
/// The digit 5 of the length of an array.
/// </summary>
public readonly struct Digit5 : IArrayLength
{
    /// <inheritdoc/>
    public static int Length => 5;
}

/// <summary>
/// The digit 6 of the length of an array.
/// </summary>
public readonly struct Digit6 : IArrayLength
{
    /// <inheritdoc/>
    public static int Length => 6;
}

/// <summary>
/// The digit 7 of the length of an array.
/// </summary>
public readonly struct Digit7 : IArrayLength
{
    /// <inheritdoc/>
    public static int Length => 7;
}

/// <summary>
/// The digit 8 of the length of an array.
/// </summary>
public readonly struct Digit8 : IArrayLength
{
    /// <inheritdoc/>
    public static int Length => 8;
}

/// <summary>
/// The digit 9 of the length of an array.
/// </summary>
public readonly struct Digit9 : IArrayLength
{
    /// <inheritdoc/>
    public static int Length => 9;
}
