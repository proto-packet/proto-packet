using System;
using System.Collections.Generic;
using System.Linq;
using ProtoPacket.Test.Messages.Collections_;
using ProtoPacket.Test.Messages.Fields;
using Xunit;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the buffers of messages through many orders of changes, which stay the encodings of the native messages.
/// </summary>
public class MessageBufTests
{
    [Fact]
    public void SetsIntegerFields()
    {
        // a field that is added or removed moves the others in place
        Steps steps = new Steps(7);
        for (int run = 0; run < 20; run++)
        {
            IntegerFields native = new IntegerFields();
            IntegerFieldsBuf buf = IntegerFieldsBuf.From(native);
            for (int step = 0; step < 100; step++)
            {
                ulong field = steps.Next(10);
                ulong? value = steps.Next(3) != 0 ? steps.NextBits() : null;
                switch (field)
                {
                    case 0:
                        native.One = unchecked((byte?)value);
                        buf.SetOne(unchecked((byte?)value));
                        break;
                    case 1:
                        native.Two = unchecked((ushort?)value);
                        buf.SetTwo(unchecked((ushort?)value));
                        break;
                    case 2:
                        native.Three = unchecked((uint?)value);
                        buf.SetThree(unchecked((uint?)value));
                        break;
                    case 3:
                        native.Four = value;
                        buf.SetFour(value);
                        break;
                    case 4:
                        native.Five = value is { } five ? Wide(five) : null;
                        buf.SetFive(value is { } wide ? Wide(wide) : null);
                        break;
                    case 5:
                        native.Six = unchecked((sbyte?)value);
                        buf.SetSix(unchecked((sbyte?)value));
                        break;
                    case 6:
                        native.Seven = unchecked((short?)value);
                        buf.SetSeven(unchecked((short?)value));
                        break;
                    case 7:
                        native.Eight = unchecked((int?)value);
                        buf.SetEight(unchecked((int?)value));
                        break;
                    case 8:
                        native.Nine = unchecked((long?)value);
                        buf.SetNine(unchecked((long?)value));
                        break;
                    default:
                        native.Ten = value is { } ten ? unchecked((Int128)Wide(ten)) : null;
                        buf.SetTen(value is { } signed ? unchecked((Int128)Wide(signed)) : null);
                        break;
                }
                Assert.Equal(native.Encode(), buf.Encode());
                Assert.Equal(native, buf.Decode());
            }
            _ = IntegerFieldsBuf.Create(buf.Bytes.Span);
        }
    }

    [Fact]
    public void SetsCollectionFields()
    {
        // the values of a field of a variable size move in place too
        Steps steps = new Steps(11);
        for (int run = 0; run < 20; run++)
        {
            Collections native = new Collections();
            CollectionsBuf buf = CollectionsBuf.From(native);
            for (int step = 0; step < 100; step++)
            {
                bool isPresent = steps.Next(3) != 0;
                int length = (int)steps.Next(4);
                switch (steps.Next(3))
                {
                    case 0:
                        List<uint>? one = isPresent
                            ? [.. Enumerable.Range(0, length).Select(index => (uint)index)]
                            : null;
                        buf.SetOne(one);
                        native.One = one;
                        break;
                    case 1:
                        List<string>? two = isPresent
                            ? [.. Enumerable.Range(0, length).Select(index => new string('x', index))]
                            : null;
                        buf.SetTwo(two);
                        native.Two = two;
                        break;
                    default:
                        ushort[]? four = isPresent ? [(ushort)length, (ushort)length, (ushort)length] : null;
                        buf.SetFour(four);
                        native.Four = four;
                        break;
                }
                Assert.Equal(native, buf.Decode());
                Assert.Equal(native.Encode(), buf.Encode());
            }
            _ = CollectionsBuf.Create(buf.Bytes.Span);
        }
    }

    /// <summary>
    /// Gets a number of 128 bits from the <paramref name="value"/>, with the <paramref name="value"/> as its high half.
    /// </summary>
    private static UInt128 Wide(ulong value)
    {
        return ((UInt128)value << 64) | ~value;
    }

    /// <summary>
    /// A generator of pseudo-random numbers, so a test goes through many orders of changes, the same ones each time.
    /// </summary>
    private sealed class Steps(ulong state)
    {
        private ulong _state = state;

        /// <summary>
        /// Gets the next number below the <paramref name="limit"/>.
        /// </summary>
        public ulong Next(ulong limit)
        {
            _state = unchecked((_state * 6_364_136_223_846_793_005) + 1_442_695_040_888_963_407);
            return (_state >> 33) % limit;
        }

        /// <summary>
        /// Gets the next number of 64 bits, from three steps.
        /// </summary>
        public ulong NextBits()
        {
            return (Next(1UL << 31) << 33) | (Next(1UL << 31) << 2) | Next(4);
        }
    }
}
