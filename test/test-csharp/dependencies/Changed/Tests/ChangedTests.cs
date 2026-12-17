using System;
using ProtoPacket.Codecs;
using ProtoPacket.Test.Cards.Deck_;
using ProtoPacket.Test.Core.Money;
using ProtoPacket.Test.Core.Shapes;
using ProtoPacket.Test.Game.Table_;
using Xunit;

namespace ProtoPacket.Test.Changed;

/// <summary>
/// Tests that a struct isn't used with a dependency from another version of its schema.
/// </summary>
public class ChangedTests
{
    private static void AssertChanged(Action code)
    {
        TypeInitializationException error = Assert.Throws<TypeInitializationException>(code);
        Exception inner = error;
        while (inner.InnerException is not null)
        {
            inner = inner.InnerException;
        }
        Assert.IsType<TypeLoadException>(inner);
        Assert.Contains("money.Amount` is from another version of its schema", inner.Message, StringComparison.Ordinal);
    }

    [Fact]
    public void Structs()
    {
        Point place = new Point { X = 1, Y = 2 };
        AssertChanged(() => new Seat { Place = place, Path = [], Currency = Currency.Euro, Hand = [] }.Encode());
        AssertChanged(() => new SeatBuilder
        {
            Place = new PointBuilder { X = 1, Y = 2 },
            Path = BuildList<PointBuilder, PointBuilder>.Of([]),
            Currency = Currency.Euro,
            Hand = BuildList<CardBuilder, CardBuilder>.Of([]),
        }.Encode());
    }

    [Fact]
    public void HeldByAnotherStruct()
    {
        AssertChanged(() => new RoundBuilder
        {
            Steps = BuildArray<StrideBuilder, StrideBuilder, Digit2>.Of(
                [new StrideBuilder { Distance = 1 }, new StrideBuilder { Distance = 2 }]),
        }.Encode());
    }

    [Fact]
    public void Bytes()
    {
        byte[] seat = new byte[23];
        AssertChanged(() => Seat.Decode(seat));
        AssertChanged(() => SeatRef.Create(seat));
        AssertChanged(() => SeatBuf.Create(seat));
        AssertChanged(() => SeatMut.Create(seat));
        AssertChanged(() => CardRef.Create(new byte[7]));
    }

    [Fact]
    public void Variants()
    {
        Move move = new Move.Leave();
        Assert.Equal(move, Move.Decode(move.Encode()));
    }
}
