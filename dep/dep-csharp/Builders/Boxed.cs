namespace ProtoPacket;

/// <summary>
/// A builder held by reference, so a builder can hold a builder of its own type.
/// </summary>
/// <remarks>
/// A builder field is boxed where the schema boxes the field.
/// </remarks>
public sealed class Boxed<T>(T value)
{
    /// <summary>
    /// Gets the value.
    /// </summary>
    public T Value { get; } = value;
}
