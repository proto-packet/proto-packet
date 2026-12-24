namespace ProtoPacket;

/// <summary>
/// The access to the fields of any message by their tag numbers.
/// </summary>
/// <remarks>
/// The native value and the buffer of every message have it.
/// </remarks>
public interface IMessage : IMessageView
{
    /// <summary>
    /// Removes the field with the <paramref name="tagNumber"/>. Returns <c>false</c> if it is absent.
    /// </summary>
    bool RemoveField(ushort tagNumber);

    /// <summary>
    /// Removes the fields that the type doesn't know.
    /// </summary>
    /// <remarks>
    /// A message in a field keeps its own unknown fields.
    /// </remarks>
    void RemoveUnknownFields();
}
