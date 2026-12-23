using System;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;
using ProtoPacket.Codecs;
using ProtoPacket.Services;
using ProtoPacket.Test.Cards.Deck_;
using ProtoPacket.Test.Core.Money;
using ProtoPacket.Test.Core.Shapes;
using ProtoPacket.Test.Game.Table_;
using Xunit;

namespace ProtoPacket.Test.Linked;

/// <summary>
/// Tests the types of a project with the types of its dependencies.
/// </summary>
public class LinkedTests
{
    private static Amount Dollars(uint units) => new Amount { Units = units, Currency = Currency.Dollar };

    private static Bill BillOf(uint units) => new Bill { Amount = Dollars(units), Note = $"bill {units}" };

    private static Seat MakeSeat() =>
        new Seat
        {
            Place = new Point { X = 1, Y = 2 },
            Path = [new Point { X = 3, Y = 4 }, new Point { X = 5, Y = 6 }],
            Tip = Dollars(7),
            Currency = Currency.Euro,
            Hand = [new Card { Rank = 8, Price = Dollars(9) }],
        };

    private static Table MakeTable() =>
        new Table
        {
            Seats = [MakeSeat(), MakeSeat()],
            Deck = new Deck
            {
                Cards = [new Card { Rank = 1, Price = Dollars(2) }],
                Prices = new SortedDictionary<Currency, Amount> { [Currency.Dollar] = Dollars(3) },
            },
            Bills = [BillOf(2), BillOf(1)],
            Payments = new SortedDictionary<Currency, Payment>
            {
                [Currency.Dollar] = new Payment.Cash(Dollars(4)),
                [Currency.Euro] = new Payment.Later(),
            },
            Paid = [BillOf(3), BillOf(4)],
            Tree = new Tree
            {
                Point = new Point { X = 1, Y = 1 },
                Branches = [new Tree { Point = new Point { X = 2, Y = 2 }, Branches = [] }],
            },
            Boxed = new Card { Rank = 5, Price = Dollars(6) },
        };

    [Fact]
    public void Structs()
    {
        Seat seat = MakeSeat();
        byte[] bytes = seat.Encode();
        byte[] expected =
        [
            1, 0, 0, 0, 2, 0, 0, 0,
            7, 0, 0, 0, 1, 0,
            2, 0,
            1,
            20, 0, 0, 0,
            3, 0, 0, 0, 4, 0, 0, 0, 5, 0, 0, 0, 6, 0, 0, 0,
            8, 9, 0, 0, 0, 1, 0,
        ];
        Assert.Equal(expected, bytes);
        Assert.Equal(seat, Seat.Decode(bytes));
        Assert.Equal(seat, SeatRef.Create(bytes).Decode());
        Assert.Equal(bytes, SeatBuf.From(seat).Encode());
        Assert.Equal(seat, Seat.FromJson(seat.ToJson()));
    }

    [Fact]
    public void Optionals()
    {
        Stride[] steps = [new Stride { Distance = 1 }, new Stride { Distance = 2 }];
        Round empty = new Round { Steps = steps };
        Round full = new Round
        {
            Stake = new Stake { Amount = Dollars(3) },
            Steps = steps,
            Currency = Currency.Euro,
            Payment = new Payment.Later(),
        };
        byte[] emptyBytes = [0, 0, 0, 0, 0, 0, 1, 2, 0, 0, 0];
        byte[] fullBytes = [3, 0, 0, 0, 1, 0, 1, 2, 2, 0, 1, 2, 0];
        foreach ((Round round, byte[] bytes) in new[] { (empty, emptyBytes), (full, fullBytes) })
        {
            Assert.Equal(bytes, round.Encode());
            Assert.Equal(round, Round.Decode(bytes));
            Assert.Equal(round, RoundRef.Create(bytes).Decode());
            Assert.Equal(bytes, RoundBuf.From(round).Encode());
            Assert.Equal(round, Round.FromJson(round.ToJson()));
        }
        Assert.Equal(
            emptyBytes,
            new RoundBuilder
            {
                Steps = BuildArray<StrideBuilder, StrideBuilder, Digit2>.Of(
                    [new StrideBuilder { Distance = 1 }, new StrideBuilder { Distance = 2 }]),
            }.Encode());
    }

    [Fact]
    public void Messages()
    {
        foreach (Table table in new[] { new Table(), MakeTable() })
        {
            byte[] bytes = table.Encode();
            Assert.Equal(table, Table.Decode(bytes));
            Assert.Equal(table, TableRef.Create(bytes).Decode());
            Assert.Equal(bytes, TableBuf.From(table).Encode());
            Assert.Equal(table, Table.FromJson(table.ToJson()));
        }
    }

    [Fact]
    public void Variants()
    {
        Payment cash = new Payment.Cash(Dollars(3));
        Move[] moves =
        [
            new Move.Play(new Card { Rank = 1, Price = Dollars(2) }),
            new Move.Pay(cash),
            new Move.Pay(new Payment.Later()),
            new Move.Leave(),
        ];
        foreach (Move move in moves)
        {
            byte[] bytes = move.Encode();
            Assert.Equal(move, Move.Decode(bytes));
            Assert.Equal(move, MoveRef.Create(bytes).Decode());
            Assert.Equal(bytes, MoveBuf.From(move).Encode());
            Assert.Equal(move, Move.FromJson(move.ToJson()));
        }
    }

    [Fact]
    public void Builders()
    {
        Seat seat = MakeSeat();
        SeatBuilder builder = SeatBuilder.From(seat);
        Assert.Equal(seat.Encode(), builder.Encode());

        BillBuilder bill = new BillBuilder
        {
            Amount = new AmountBuilder { Units = 1, Currency = Currency.Dollar },
            Note = "bill 1",
        };
        byte[] bytes = new TableBuilder
        {
            Bills = BuildList<BillBuilder, BillBuilder>.Of([bill]),
        }.Encode();
        Assert.Equal(new Table { Bills = [BillOf(1)] }, Table.Decode(bytes));
    }

    [Fact]
    public void EditsInPlace()
    {
        byte[] bytes = MakeSeat().Encode();
        SeatMut mut = SeatMut.Create(bytes);
        mut.SetPlace(new Point { X = 10, Y = 20 });
        mut.SetCurrency(Currency.Dollar);
        mut.SetTip(null);
        Seat expected = MakeSeat();
        expected.Place = new Point { X = 10, Y = 20 };
        expected.Currency = Currency.Dollar;
        expected.Tip = null;
        Assert.Equal(expected, Seat.Decode(bytes));
    }

    [Fact]
    public void InvalidBytes()
    {
        // the currency of the tip is zero, which a dependency checks
        byte[] tip = MakeSeat().Encode();
        tip[12] = 0;
        Assert.Throws<PacketException>(() => Seat.Decode(tip));
        Assert.Throws<PacketException>(() => SeatRef.Create(tip));

        // the currency of the card in the hand is zero, which a dependency of a dependency checks
        byte[] hand = MakeSeat().Encode();
        hand[^2] = 0;
        Assert.Throws<PacketException>(() => Seat.Decode(hand));
        Assert.Throws<PacketException>(() => SeatRef.Create(hand));
    }

    private sealed class TestDealer : IDealer<NoContext>
    {
        public Task<Card> DealAsync(NoContext context, Deck request, CancellationToken cancellationToken) =>
            Task.FromResult(request.Cards![0]);

        public Task<Payment> PayAsync(NoContext context, Bill request, CancellationToken cancellationToken) =>
            Task.FromResult<Payment>(new Payment.Cash(request.Amount!));
    }

    private sealed class TestShuffler : IShuffler<NoContext>
    {
        public Task<Deck> ShuffleAsync(NoContext context, Deck request, CancellationToken cancellationToken) =>
            Task.FromResult(request);
    }

    [Fact]
    public async Task SubServices()
    {
        CancellationToken none = CancellationToken.None;
        CasinoClient casino = new CasinoClient(
            new LocalTransport(new DealerService<NoContext>(new TestDealer())));
        Assert.Equal(new Payment.Cash(Dollars(5)), await casino.Dealer.PayAsync(BillOf(5), none));

        // a sub-service of a dependency
        casino = new CasinoClient(
            new LocalTransport(new ShufflerService<NoContext>(new TestShuffler())));
        Deck deck = new Deck { Cards = [new Card { Rank = 1, Price = Dollars(2) }] };
        Assert.Equal(deck, await casino.Shuffler.ShuffleAsync(deck, none));
    }

    [Fact]
    public async Task Services()
    {
        DealerService<NoContext> service = new DealerService<NoContext>(new TestDealer());
        foreach (Format format in Enum.GetValues<Format>())
        {
            LocalTransport<NoContext> transport = new LocalTransport(service).WithFormat(format);
            DealerClient client = new DealerClient(transport);
            Card card = new Card { Rank = 1, Price = Dollars(2) };
            Assert.Equal(card, await client.DealAsync(new Deck { Cards = [card] }, CancellationToken.None));
            Assert.Equal(new Payment.Cash(Dollars(5)), await client.PayAsync(BillOf(5), CancellationToken.None));
        }
    }
}
