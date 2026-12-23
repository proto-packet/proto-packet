package tests

import (
	"bytes"
	"context"
	"reflect"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/test-go/dependencies/cards/deck"
	"github.com/proto-packet/proto-packet/test/test-go/dependencies/core/money"
	"github.com/proto-packet/proto-packet/test/test-go/dependencies/core/shapes"
	"github.com/proto-packet/proto-packet/test/test-go/dependencies/game/table"
)

func dollars(units uint32) money.Amount {
	return money.Amount{Units: units, Currency: money.CurrencyDollar}
}

func billOf(units uint32, note string) money.Bill {
	return money.Bill{
		Amount: protopacket.Some(dollars(units)),
		Note:   protopacket.Some(note),
	}
}

func makeSeat() table.Seat {
	return table.Seat{
		Place:    shapes.Point{X: 1, Y: 2},
		Path:     []shapes.Point{{X: 3, Y: 4}, {X: 5, Y: 6}},
		Tip:      protopacket.Some(dollars(7)),
		Currency: money.CurrencyEuro,
		Hand:     []deck.Card{{Rank: 8, Price: dollars(9)}},
	}
}

func makeTable() table.Table {
	return table.Table{
		Seats: protopacket.Some([]table.Seat{makeSeat(), makeSeat()}),
		Deck: protopacket.Some(deck.Deck{
			Cards:  protopacket.Some([]deck.Card{{Rank: 1, Price: dollars(2)}}),
			Prices: protopacket.Some(map[money.Currency]money.Amount{money.CurrencyDollar: dollars(3)}),
		}),
		Bills: protopacket.Some([]money.Bill{billOf(2, "bill 2"), billOf(1, "bill 1")}),
		Payments: protopacket.Some(map[money.Currency]money.Payment{
			money.CurrencyDollar: &money.PaymentCash{Value: dollars(4)},
			money.CurrencyEuro:   &money.PaymentLater{},
		}),
		Paid: protopacket.Some([]money.Bill{billOf(3, "bill 3"), billOf(4, "bill 4")}),
		Tree: protopacket.Some(shapes.Tree{
			Point: shapes.Point{X: 1, Y: 1},
			Branches: []shapes.Tree{
				{Point: shapes.Point{X: 2, Y: 2}},
			},
		}),
		Boxed: &deck.Card{Rank: 5, Price: dollars(6)},
	}
}

func TestDependencyStructs(t *testing.T) {
	seat := makeSeat()
	encoded, err := seat.MarshalBinary()
	if err != nil {
		t.Fatalf("marshal seat: %v", err)
	}
	expected := []byte{
		1, 0, 0, 0, 2, 0, 0, 0,
		7, 0, 0, 0, 1, 0,
		2, 0,
		1,
		20, 0, 0, 0,
		3, 0, 0, 0, 4, 0, 0, 0, 5, 0, 0, 0, 6, 0, 0, 0,
		8, 9, 0, 0, 0, 1, 0,
	}
	if !bytes.Equal(encoded, expected) {
		t.Fatalf("seat bytes: got %v, want %v", encoded, expected)
	}
	var decoded table.Seat
	if err := decoded.UnmarshalBinary(encoded); err != nil {
		t.Fatalf("unmarshal seat: %v", err)
	}
	if !reflect.DeepEqual(decoded, seat) {
		t.Fatalf("decoded seat: got %+v, want %+v", decoded, seat)
	}
	ref, err := table.NewSeatRef(encoded)
	if err != nil {
		t.Fatalf("seat ref: %v", err)
	}
	if got := ref.Decode(); !reflect.DeepEqual(got, seat) {
		t.Fatalf("seat ref decode: got %+v, want %+v", got, seat)
	}
	buf, err := table.SeatBufOf(&seat)
	if err != nil {
		t.Fatalf("seat buf: %v", err)
	}
	bufBytes, err := buf.MarshalBinary()
	if err != nil {
		t.Fatalf("seat buf marshal: %v", err)
	}
	if !bytes.Equal(bufBytes, encoded) {
		t.Fatalf("seat buf bytes mismatch")
	}
	text, err := seat.MarshalJSON()
	if err != nil {
		t.Fatalf("seat marshal json: %v", err)
	}
	var fromJSON table.Seat
	if err := fromJSON.UnmarshalJSON(text); err != nil {
		t.Fatalf("seat unmarshal json: %v", err)
	}
	if !reflect.DeepEqual(fromJSON, seat) {
		t.Fatalf("seat json roundtrip: got %+v, want %+v", fromJSON, seat)
	}
}

func TestDependencyOptionals(t *testing.T) {
	steps := [2]shapes.Stride{{Distance: 1}, {Distance: 2}}
	empty := table.Round{Steps: steps}
	full := table.Round{
		Stake:    protopacket.Some(table.Stake{Amount: dollars(3)}),
		Steps:    steps,
		Currency: protopacket.Some(money.CurrencyEuro),
		Payment:  protopacket.Some[money.Payment](&money.PaymentLater{}),
	}
	cases := []struct {
		round table.Round
		want  []byte
	}{
		{empty, []byte{0, 0, 0, 0, 0, 0, 1, 2, 0, 0, 0}},
		{full, []byte{3, 0, 0, 0, 1, 0, 1, 2, 2, 0, 1, 2, 0}},
	}
	for _, tc := range cases {
		encoded, err := tc.round.MarshalBinary()
		if err != nil {
			t.Fatalf("marshal round: %v", err)
		}
		if !bytes.Equal(encoded, tc.want) {
			t.Fatalf("round bytes: got %v, want %v", encoded, tc.want)
		}
		var decoded table.Round
		if err := decoded.UnmarshalBinary(encoded); err != nil {
			t.Fatalf("unmarshal round: %v", err)
		}
		if !reflect.DeepEqual(decoded, tc.round) {
			t.Fatalf("round decode: got %+v, want %+v", decoded, tc.round)
		}
		ref, err := table.NewRoundRef(encoded)
		if err != nil {
			t.Fatalf("round ref: %v", err)
		}
		if got := ref.Decode(); !reflect.DeepEqual(got, tc.round) {
			t.Fatalf("round ref decode: got %+v, want %+v", got, tc.round)
		}
		text, err := tc.round.MarshalJSON()
		if err != nil {
			t.Fatalf("round json: %v", err)
		}
		var fromJSON table.Round
		if err := fromJSON.UnmarshalJSON(text); err != nil {
			t.Fatalf("round unmarshal json: %v", err)
		}
		if !reflect.DeepEqual(fromJSON, tc.round) {
			t.Fatalf("round json roundtrip: got %+v, want %+v", fromJSON, tc.round)
		}
	}
}

func TestDependencyMessages(t *testing.T) {
	for _, tbl := range []table.Table{{}, makeTable()} {
		encoded, err := tbl.MarshalBinary()
		if err != nil {
			t.Fatalf("marshal table: %v", err)
		}
		var decoded table.Table
		if err := decoded.UnmarshalBinary(encoded); err != nil {
			t.Fatalf("unmarshal table: %v", err)
		}
		if !reflect.DeepEqual(decoded, tbl) {
			t.Fatalf("table decode: got %+v, want %+v", decoded, tbl)
		}
		ref, err := table.NewTableRef(encoded)
		if err != nil {
			t.Fatalf("table ref: %v", err)
		}
		if got := ref.Decode(); !reflect.DeepEqual(got, tbl) {
			t.Fatalf("table ref decode: got %+v, want %+v", got, tbl)
		}
		buf, err := table.TableBufOf(&tbl)
		if err != nil {
			t.Fatalf("table buf: %v", err)
		}
		bufBytes, err := buf.MarshalBinary()
		if err != nil {
			t.Fatalf("table buf marshal: %v", err)
		}
		if !bytes.Equal(bufBytes, encoded) {
			t.Fatalf("table buf bytes mismatch")
		}
		text, err := tbl.MarshalJSON()
		if err != nil {
			t.Fatalf("table json: %v", err)
		}
		var fromJSON table.Table
		if err := fromJSON.UnmarshalJSON(text); err != nil {
			t.Fatalf("table unmarshal json: %v", err)
		}
		if !reflect.DeepEqual(fromJSON, tbl) {
			t.Fatalf("table json roundtrip: got %+v, want %+v", fromJSON, tbl)
		}
	}
}

func TestDependencyVariants(t *testing.T) {
	moves := []table.Move{
		&table.MovePlay{Value: deck.Card{Rank: 1, Price: dollars(2)}},
		&table.MovePay{Value: &money.PaymentCash{Value: dollars(3)}},
		&table.MovePay{Value: &money.PaymentLater{}},
		&table.MoveLeave{},
	}
	for _, mv := range moves {
		encoded, err := protopacket.Marshal(mv)
		if err != nil {
			t.Fatalf("marshal move: %v", err)
		}
		decoded, err := table.UnmarshalMove(encoded)
		if err != nil {
			t.Fatalf("unmarshal move: %v", err)
		}
		if !reflect.DeepEqual(decoded, mv) {
			t.Fatalf("move decode: got %+v, want %+v", decoded, mv)
		}
		ref, err := table.NewMoveRef(encoded)
		if err != nil {
			t.Fatalf("move ref: %v", err)
		}
		if got := ref.Decode(); !reflect.DeepEqual(got, mv) {
			t.Fatalf("move ref decode: got %+v, want %+v", got, mv)
		}
		buf, err := table.MoveBufOf(mv)
		if err != nil {
			t.Fatalf("move buf: %v", err)
		}
		bufBytes, err := buf.MarshalBinary()
		if err != nil {
			t.Fatalf("move buf marshal: %v", err)
		}
		if !bytes.Equal(bufBytes, encoded) {
			t.Fatalf("move buf bytes mismatch")
		}
		text, err := protopacket.MarshalJSON(mv)
		if err != nil {
			t.Fatalf("move json: %v", err)
		}
		fromJSON, err := table.UnmarshalMoveJSON(text)
		if err != nil {
			t.Fatalf("move unmarshal json: %v", err)
		}
		if !reflect.DeepEqual(fromJSON, mv) {
			t.Fatalf("move json roundtrip: got %+v, want %+v", fromJSON, mv)
		}
	}
}

func TestDependencyBuilders(t *testing.T) {
	seat := makeSeat()
	builder := table.SeatBuilderOf(&seat)
	got, err := builder.MarshalBinary()
	if err != nil {
		t.Fatalf("seat builder marshal: %v", err)
	}
	want, err := seat.MarshalBinary()
	if err != nil {
		t.Fatalf("seat marshal: %v", err)
	}
	if !bytes.Equal(got, want) {
		t.Fatalf("seat builder bytes mismatch")
	}

	built, err := (&table.TableBuilder{
		Bills: protopacket.Some[protopacket.Elements[money.Bill]](
			protopacket.Slice[money.Bill]{billOf(1, "bill 1")},
		),
	}).MarshalBinary()
	if err != nil {
		t.Fatalf("table builder marshal: %v", err)
	}
	var decoded table.Table
	if err := decoded.UnmarshalBinary(built); err != nil {
		t.Fatalf("table unmarshal: %v", err)
	}
	wantTable := table.Table{Bills: protopacket.Some([]money.Bill{billOf(1, "bill 1")})}
	if !reflect.DeepEqual(decoded, wantTable) {
		t.Fatalf("table builder decode: got %+v, want %+v", decoded, wantTable)
	}
}

func TestDependencyEditsInPlace(t *testing.T) {
	seat := makeSeat()
	encoded, err := seat.MarshalBinary()
	if err != nil {
		t.Fatalf("marshal seat: %v", err)
	}
	mut, err := table.NewSeatMut(encoded)
	if err != nil {
		t.Fatalf("seat mut: %v", err)
	}
	if err := mut.SetPlace(shapes.Point{X: 10, Y: 20}); err != nil {
		t.Fatalf("set place: %v", err)
	}
	if err := mut.SetCurrency(money.CurrencyDollar); err != nil {
		t.Fatalf("set currency: %v", err)
	}
	if err := mut.SetTip(protopacket.None[money.Amount]()); err != nil {
		t.Fatalf("clear tip: %v", err)
	}
	expected := makeSeat()
	expected.Place = shapes.Point{X: 10, Y: 20}
	expected.Currency = money.CurrencyDollar
	expected.Tip = protopacket.None[money.Amount]()
	var decoded table.Seat
	if err := decoded.UnmarshalBinary(encoded); err != nil {
		t.Fatalf("unmarshal edited seat: %v", err)
	}
	if !reflect.DeepEqual(decoded, expected) {
		t.Fatalf("edited seat: got %+v, want %+v", decoded, expected)
	}
}

func TestDependencyInvalidBytes(t *testing.T) {
	seat := makeSeat()
	encoded, err := seat.MarshalBinary()
	if err != nil {
		t.Fatalf("marshal seat: %v", err)
	}

	tip := bytes.Clone(encoded)
	tip[12] = 0
	var decoded table.Seat
	if err := decoded.UnmarshalBinary(tip); err == nil {
		t.Fatal("expected error for zero tip currency")
	}
	if _, err := table.NewSeatRef(tip); err == nil {
		t.Fatal("expected ref error for zero tip currency")
	}

	hand := bytes.Clone(encoded)
	hand[len(hand)-2] = 0
	if err := decoded.UnmarshalBinary(hand); err == nil {
		t.Fatal("expected error for zero card currency")
	}
	if _, err := table.NewSeatRef(hand); err == nil {
		t.Fatal("expected ref error for zero card currency")
	}
}

type testDealer struct{}

func (testDealer) Deal(_ context.Context, request deck.Deck) (deck.Card, error) {
	return request.Cards.Value[0], nil
}

func (testDealer) Pay(_ context.Context, request money.Bill) (money.Payment, error) {
	return &money.PaymentCash{Value: request.Amount.Value}, nil
}

type testShuffler struct{}

func (testShuffler) Shuffle(_ context.Context, request deck.Deck) (deck.Deck, error) {
	return request, nil
}

func TestDependencySubServices(t *testing.T) {
	ctx := context.Background()
	dealer := protopacket.NewLocalTransport(table.NewDealerService(testDealer{}))
	paid, err := table.NewCasinoClient(dealer).Dealer().Pay(ctx, billOf(5, "bill 5"))
	if err != nil || !reflect.DeepEqual(paid, &money.PaymentCash{Value: dollars(5)}) {
		t.Errorf("pay: %+v, %v", paid, err)
	}

	// a sub-service of a dependency
	shuffler := protopacket.NewLocalTransport(deck.NewShufflerService(testShuffler{}))
	cards := deck.Deck{Cards: protopacket.Some([]deck.Card{{Rank: 1, Price: dollars(2)}})}
	shuffled, err := table.NewCasinoClient(shuffler).Shuffler().Shuffle(ctx, cards)
	if err != nil || !reflect.DeepEqual(shuffled, cards) {
		t.Errorf("shuffle: %+v, %v", shuffled, err)
	}
}

func TestDependencyServices(t *testing.T) {
	service := table.NewDealerService(testDealer{})
	for _, format := range []protopacket.Format{protopacket.FormatBinary, protopacket.FormatJSON} {
		transport := protopacket.NewLocalTransport(service).WithFormat(format)
		client := table.NewDealerClient(transport)
		card := deck.Card{Rank: 1, Price: dollars(2)}
		gotCard, err := client.Deal(context.Background(), deck.Deck{
			Cards: protopacket.Some([]deck.Card{card}),
		})
		if err != nil {
			t.Fatalf("deal (%v): %v", format, err)
		}
		if gotCard != card {
			t.Fatalf("deal (%v): got %+v, want %+v", format, gotCard, card)
		}
		gotPay, err := client.Pay(context.Background(), billOf(5, "bill 5"))
		if err != nil {
			t.Fatalf("pay (%v): %v", format, err)
		}
		wantPay := &money.PaymentCash{Value: dollars(5)}
		if !reflect.DeepEqual(gotPay, wantPay) {
			t.Fatalf("pay (%v): got %+v, want %+v", format, gotPay, wantPay)
		}
	}
}
