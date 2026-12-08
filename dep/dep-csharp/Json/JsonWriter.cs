using System;
using System.Buffers;
using System.Buffers.Text;
using System.Globalization;
using System.Text;
using System.Text.Unicode;

namespace ProtoPacket.Codecs;

/// <summary>
/// A writer of compact JSON text, in UTF-8.
/// </summary>
/// <remarks>
/// <list type="bullet">
/// <item>A string escapes <c>"</c>, <c>\</c> and the control characters, and nothing else.</item>
/// <item>A float is the shortest text that reads back as it, as Rust writes it.</item>
/// <item>The writer puts the commas between the values.</item>
/// <item>The writer returns its buffer to the pool when it is disposed.</item>
/// </list>
/// </remarks>
public sealed class JsonWriter : IDisposable
{
    private const string Hex = "0123456789abcdef";

    private byte[] _buffer;
    private int _position;
    private bool _isAfterValue;

    /// <summary>
    /// Creates a new writer.
    /// </summary>
    public JsonWriter()
    {
        _buffer = ArrayPool<byte>.Shared.Rent(256);
    }

    /// <summary>
    /// Gets the UTF-8 text written.
    /// </summary>
    public ReadOnlySpan<byte> Written => _buffer.AsSpan(0, _position);

    /// <summary>
    /// Gets the text written.
    /// </summary>
    public override string ToString()
    {
        return Encoding.UTF8.GetString(Written);
    }

    /// <summary>
    /// Starts an object.
    /// </summary>
    public void StartObject()
    {
        StartValue();
        Put((byte)'{');
        _isAfterValue = false;
    }

    /// <summary>
    /// Ends an object.
    /// </summary>
    public void EndObject()
    {
        Put((byte)'}');
        _isAfterValue = true;
    }

    /// <summary>
    /// Starts an array.
    /// </summary>
    public void StartArray()
    {
        StartValue();
        Put((byte)'[');
        _isAfterValue = false;
    }

    /// <summary>
    /// Ends an array.
    /// </summary>
    public void EndArray()
    {
        Put((byte)']');
        _isAfterValue = true;
    }

    /// <summary>
    /// Writes the name of a property, which is UTF-8 text that needs no escapes. (ex: a field name)
    /// </summary>
    public void Name(ReadOnlySpan<byte> name)
    {
        StartValue();
        Span<byte> target = Reserve(name.Length + 3);
        target[0] = (byte)'"';
        name.CopyTo(target[1..]);
        target[^2] = (byte)'"';
        target[^1] = (byte)':';
        _isAfterValue = false;
    }

    /// <summary>
    /// Writes the name of a property, which is the <paramref name="text"/>.
    /// </summary>
    /// <exception cref="PacketException">The text has a surrogate that isn't in a pair.</exception>
    public void NameText(string text)
    {
        Text(text);
        Put((byte)':');
        _isAfterValue = false;
    }

    /// <summary>
    /// Writes the name of a property, which is the text of the <paramref name="value"/>.
    /// </summary>
    public void NameNumber<T>(T value)
        where T : IUtf8SpanFormattable
    {
        Quoted(value);
        Put((byte)':');
        _isAfterValue = false;
    }

    /// <summary>
    /// Writes <c>null</c>.
    /// </summary>
    public void Null()
    {
        Literal("null"u8);
    }

    /// <summary>
    /// Writes the <paramref name="value"/>.
    /// </summary>
    public void Bool(bool value)
    {
        Literal(value ? "true"u8 : "false"u8);
    }

    /// <summary>
    /// Writes the <paramref name="value"/> as a number.
    /// </summary>
    public void Number<T>(T value)
        where T : IUtf8SpanFormattable
    {
        StartValue();
        Format(value);
        _isAfterValue = true;
    }

    /// <summary>
    /// Writes the <paramref name="value"/> as the text of its number, so it isn't read as a float.
    /// </summary>
    public void Quoted<T>(T value)
        where T : IUtf8SpanFormattable
    {
        StartValue();
        Put((byte)'"');
        Format(value);
        Put((byte)'"');
        _isAfterValue = true;
    }

    /// <summary>
    /// Writes the <paramref name="value"/>, as its shortest number or as the text of its name.
    /// </summary>
    public void F64(double value)
    {
        if (!double.IsFinite(value))
        {
            NonFinite(double.IsNaN(value), value > 0);
            return;
        }
        StartValue();
        int written = FloatText.Format(value, Reserve(FloatText.MaxLength));
        _position -= FloatText.MaxLength - written;
        _isAfterValue = true;
    }

    /// <summary>
    /// Writes the <paramref name="value"/>, as its shortest number or as the text of its name.
    /// </summary>
    public void F32(float value)
    {
        if (!float.IsFinite(value))
        {
            NonFinite(float.IsNaN(value), value > 0);
            return;
        }
        StartValue();
        int written = FloatText.Format(value, Reserve(FloatText.MaxLength));
        _position -= FloatText.MaxLength - written;
        _isAfterValue = true;
    }

    /// <summary>
    /// Writes the <paramref name="text"/> as a string.
    /// </summary>
    /// <exception cref="PacketException">The text has a surrogate that isn't in a pair.</exception>
    public void Text(string text)
    {
        Text(text.AsSpan());
    }

    /// <summary>
    /// Writes the <paramref name="text"/> as a string.
    /// </summary>
    /// <exception cref="PacketException">The text has a surrogate that isn't in a pair.</exception>
    public void Text(ReadOnlySpan<char> text)
    {
        StartValue();
        Put((byte)'"');
        int start = 0;
        for (int index = 0; index < text.Length; index++)
        {
            char c = text[index];
            if (c < 0x20 || c == '"' || c == '\\')
            {
                Utf8Text(text[start..index]);
                Escape(c);
                start = index + 1;
            }
        }
        Utf8Text(text[start..]);
        Put((byte)'"');
        _isAfterValue = true;
    }

    /// <summary>
    /// Writes the UTF-8 <paramref name="text"/> as a string, without escapes. (ex: a case name)
    /// </summary>
    public void PlainString(ReadOnlySpan<byte> text)
    {
        StartValue();
        Span<byte> target = Reserve(text.Length + 2);
        target[0] = (byte)'"';
        text.CopyTo(target[1..]);
        target[^1] = (byte)'"';
        _isAfterValue = true;
    }

    /// <summary>
    /// Writes the <paramref name="bytes"/> as base-64 text, with its <c>=</c> padding.
    /// </summary>
    public void Base64(ReadOnlySpan<byte> bytes)
    {
        StartValue();
        Put((byte)'"');
        int length = System.Buffers.Text.Base64.GetMaxEncodedToUtf8Length(bytes.Length);
        System.Buffers.Text.Base64.EncodeToUtf8(bytes, Reserve(length), out _, out _);
        Put((byte)'"');
        _isAfterValue = true;
    }

    /// <summary>
    /// Returns the buffer to the pool.
    /// </summary>
    public void Dispose()
    {
        byte[] buffer = _buffer;
        _buffer = [];
        _position = 0;
        if (buffer.Length > 0)
        {
            ArrayPool<byte>.Shared.Return(buffer);
        }
    }

    /// <summary>
    /// Writes a NaN or an infinity as the text of its name.
    /// </summary>
    private void NonFinite(bool isNaN, bool isPositive)
    {
        if (isNaN)
        {
            PlainString("NaN"u8);
        }
        else
        {
            PlainString(isPositive ? "Infinity"u8 : "-Infinity"u8);
        }
    }

    /// <summary>
    /// Writes the <paramref name="literal"/> as a value.
    /// </summary>
    private void Literal(ReadOnlySpan<byte> literal)
    {
        StartValue();
        literal.CopyTo(Reserve(literal.Length));
        _isAfterValue = true;
    }

    /// <summary>
    /// Writes the text of the <paramref name="value"/>.
    /// </summary>
    private void Format<T>(T value)
        where T : IUtf8SpanFormattable
    {
        Span<byte> target = Reserve(48);
        if (!value.TryFormat(target, out int written, default, CultureInfo.InvariantCulture))
        {
            throw new InvalidOperationException("a number is longer than its buffer");
        }
        _position -= 48 - written;
    }

    /// <summary>
    /// Writes the UTF-8 bytes of the <paramref name="text"/>.
    /// </summary>
    /// <exception cref="PacketException">The text has a surrogate that isn't in a pair.</exception>
    private void Utf8Text(ReadOnlySpan<char> text)
    {
        if (text.IsEmpty)
        {
            return;
        }
        int most = text.Length <= 1 << 20 ? text.Length * 3 : Encoding.UTF8.GetByteCount(text);
        Span<byte> target = Reserve(most);
        OperationStatus status = Utf8.FromUtf16(text, target, out _, out int written, false);
        if (status != OperationStatus.Done)
        {
            throw new PacketException(PacketError.InvalidUtf8);
        }
        _position -= most - written;
    }

    /// <summary>
    /// Writes the escape of the <paramref name="c"/>.
    /// </summary>
    private void Escape(char c)
    {
        Put((byte)'\\');
        switch (c)
        {
            case '"':
                Put((byte)'"');
                break;
            case '\\':
                Put((byte)'\\');
                break;
            case '\b':
                Put((byte)'b');
                break;
            case '\f':
                Put((byte)'f');
                break;
            case '\n':
                Put((byte)'n');
                break;
            case '\r':
                Put((byte)'r');
                break;
            case '\t':
                Put((byte)'t');
                break;
            default:
                Span<byte> target = Reserve(5);
                target[0] = (byte)'u';
                target[1] = (byte)'0';
                target[2] = (byte)'0';
                target[3] = (byte)Hex[c >> 4];
                target[4] = (byte)Hex[c & 0xF];
                break;
        }
    }

    /// <summary>
    /// Writes the comma before a value, unless it is the first of its object or array.
    /// </summary>
    private void StartValue()
    {
        if (_isAfterValue)
        {
            Put((byte)',');
        }
    }

    /// <summary>
    /// Writes the byte.
    /// </summary>
    private void Put(byte value)
    {
        if (_position == _buffer.Length)
        {
            Grow(1);
        }
        _buffer[_position] = value;
        _position++;
    }

    /// <summary>
    /// Writes the <paramref name="size"/> of bytes later, and gets their span.
    /// </summary>
    private Span<byte> Reserve(int size)
    {
        if (_buffer.Length - _position < size)
        {
            Grow(size);
        }
        Span<byte> span = _buffer.AsSpan(_position, size);
        _position += size;
        return span;
    }

    /// <summary>
    /// Grows the buffer so the <paramref name="size"/> of bytes fits after the position.
    /// </summary>
    /// <exception cref="PacketException">The text would be larger than an array.</exception>
    private void Grow(int size)
    {
        long needed = (long)_position + size;
        if (needed > Array.MaxLength)
        {
            throw new PacketException(PacketError.TooLarge);
        }
        long doubled = Math.Min((long)_buffer.Length * 2, Array.MaxLength);
        byte[] buffer = ArrayPool<byte>.Shared.Rent((int)Math.Max(needed, doubled));
        _buffer.AsSpan(0, _position).CopyTo(buffer);
        if (_buffer.Length > 0)
        {
            ArrayPool<byte>.Shared.Return(_buffer);
        }
        _buffer = buffer;
    }
}
