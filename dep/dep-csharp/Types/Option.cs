using System;
using System.Collections.Generic;
using System.Diagnostics.CodeAnalysis;

namespace ProtoPacket;

/// <summary>
/// An optional value of an optional type, where absent and present without a value are apart.
/// </summary>
/// <remarks>
/// An optional value of any other type is a nullable value. (ex: <c>int?</c>)
/// </remarks>
/// <typeparam name="T">The type of the value, which is nullable.</typeparam>
public readonly struct Option<T> : IEquatable<Option<T>>
{
    private readonly T _value;

    /// <summary>
    /// Creates a new present option of the <paramref name="value"/>.
    /// </summary>
    public Option(T value)
    {
        _value = value;
        HasValue = true;
    }

    /// <summary>
    /// Gets the absent option.
    /// </summary>
    public static Option<T> None => default;

    /// <summary>
    /// Checks if the option is present.
    /// </summary>
    public bool HasValue { get; }

    /// <summary>
    /// Gets the value of the present option.
    /// </summary>
    /// <exception cref="InvalidOperationException">The option is absent.</exception>
    public T Value => HasValue
        ? _value
        : throw new InvalidOperationException("the option is absent");

    /// <summary>
    /// Checks if two options are equal.
    /// </summary>
    public static bool operator ==(Option<T> left, Option<T> right)
    {
        return left.Equals(right);
    }

    /// <summary>
    /// Checks if two options aren't equal.
    /// </summary>
    public static bool operator !=(Option<T> left, Option<T> right)
    {
        return !left.Equals(right);
    }

    /// <summary>
    /// Gets the value, if the option is present.
    /// </summary>
    public bool TryGetValue([MaybeNullWhen(false)] out T value)
    {
        value = _value;
        return HasValue;
    }

    /// <inheritdoc/>
    public bool Equals(Option<T> other)
    {
        return HasValue == other.HasValue
            && (!HasValue || EqualityComparer<T>.Default.Equals(_value, other._value));
    }

    /// <inheritdoc/>
    public override bool Equals(object? obj)
    {
        return obj is Option<T> other && Equals(other);
    }

    /// <inheritdoc/>
    public override int GetHashCode()
    {
        return HasValue ? HashCode.Combine(true, _value) : 0;
    }

    /// <summary>
    /// Gets the text of the value, or <c>None</c> if the option is absent.
    /// </summary>
    public override string ToString()
    {
        return HasValue ? $"Some({_value})" : "None";
    }
}
