import assert from 'node:assert/strict';
import { test } from 'node:test';
import { type Format, LocalTransport, mapList, PacketError, ServiceError } from 'proto-packet';
import { type Card, type Deck, type Shuffler, ShufflerService } from 'proto-packet-test-cards/deck';
import type { Amount, Bill, Currency, Payment } from 'proto-packet-test-core/money';
import type { Stride } from 'proto-packet-test-core/shapes';
import {
  CasinoClient,
  type Dealer,
  DealerClient,
  DealerService,
  Move,
  MoveBuf,
  MoveRef,
  Round,
  RoundBuf,
  RoundRef,
  Seat,
  SeatBuf,
  SeatMut,
  SeatRef,
  Table,
  TableBuf,
  TableRef,
} from 'proto-packet-test-game/table';

/** Gets an amount in dollars. */
function dollars(units: number): Amount {
  return { units, currency: 'Dollar' };
}

/** Gets a bill for the `units` of dollars. */
function bill(units: number): Bill {
  return { amount: dollars(units), note: `bill ${units}` };
}

/** Gets a seat with every field set. */
function makeSeat(): Seat {
  return {
    place: { x: 1, y: 2 },
    path: [
      { x: 3, y: 4 },
      { x: 5, y: 6 },
    ],
    tip: dollars(7),
    currency: 'Euro',
    hand: [{ rank: 8, price: dollars(9) }],
  };
}

/** Gets a table with every field set. */
function makeTable(): Table {
  return {
    seats: [makeSeat()],
    deck: {
      cards: [
        { rank: 1, price: dollars(2) },
        { rank: 3, price: dollars(4) },
      ],
    },
    bills: [bill(1), bill(2)],
    payments: new Map<Currency, Payment>([
      ['Dollar', { case: 'Cash', value: dollars(10) }],
      ['Euro', { case: 'Later' }],
    ]),
    paid: new Set<Bill>([bill(3), bill(4)]),
    tree: { point: { x: 1, y: 1 }, branches: [{ point: { x: 2, y: 2 }, branches: [] }] },
    boxed: { rank: 5, price: dollars(6) },
  };
}

const dealer: Dealer = {
  async deal(_context: void, request: Deck): Promise<Card> {
    const first: Card | undefined = request.cards?.[0];
    if (first === undefined) {
      throw new ServiceError('BadRequest');
    }
    return first;
  },
  async pay(_context: void, request: Bill): Promise<Payment> {
    if (request.amount === undefined) {
      throw new ServiceError('BadRequest');
    }
    return { case: 'Cash', value: request.amount };
  },
};

const shuffler: Shuffler = {
  async shuffle(_context: void, request: Deck): Promise<Deck> {
    return request;
  },
};

test('structs with types of dependencies encode, decode, view & convert to JSON', (): void => {
  const seat: Seat = makeSeat();
  const bytes: Uint8Array = Seat.encode(seat);
  const expected: Uint8Array = Uint8Array.of(
    1,
    0,
    0,
    0,
    2,
    0,
    0,
    0,
    7,
    0,
    0,
    0,
    1,
    0,
    2,
    0,
    1,
    20,
    0,
    0,
    0,
    3,
    0,
    0,
    0,
    4,
    0,
    0,
    0,
    5,
    0,
    0,
    0,
    6,
    0,
    0,
    0,
    8,
    9,
    0,
    0,
    0,
    1,
    0,
  );
  assert.deepEqual(bytes, expected);
  assert.deepEqual(Seat.decode(bytes), seat);
  assert.deepEqual(new SeatRef(bytes).$decode(), seat);
  assert.deepEqual(SeatBuf.from(seat).$bytes, bytes);
  assert.deepEqual(Seat.fromJson(Seat.toJson(seat)), seat);
});

test('optional dependency types & renamed dependency types encode as expected', (): void => {
  const steps: Stride[] = [{ distance: 1 }, { distance: 2 }];
  const cases: [Round, Uint8Array][] = [
    [
      { stake: undefined, steps, currency: undefined, payment: undefined },
      Uint8Array.of(0, 0, 0, 0, 0, 0, 1, 2, 0, 0, 0),
    ],
    [
      {
        stake: { amount: dollars(3) },
        steps,
        currency: 'Euro',
        payment: { case: 'Later' },
      },
      Uint8Array.of(3, 0, 0, 0, 1, 0, 1, 2, 2, 0, 1, 2, 0),
    ],
  ];
  for (const [round, expected] of cases) {
    const bytes: Uint8Array = Round.encode(round);
    assert.deepEqual(bytes, expected);
    assert.deepEqual(Round.decode(bytes), round);
    assert.deepEqual(new RoundRef(bytes).$decode(), round);
    assert.deepEqual(RoundBuf.from(round).$bytes, bytes);
    assert.deepEqual(Round.fromJson(Round.toJson(round)), round);
  }
});

test('messages & variants with types of dependencies round-trip', (): void => {
  for (const table of [{}, makeTable()] satisfies Table[]) {
    const bytes: Uint8Array = Table.encode(table);
    assert.deepEqual(Table.decode(bytes), table);
    assert.deepEqual(new TableRef(bytes).$decode(), table);
    assert.deepEqual(TableBuf.from(table).$bytes, bytes);
    assert.deepEqual(Table.fromJson(Table.toJson(table)), table);
  }
  const moves: Move[] = [
    { case: 'Play', value: { rank: 1, price: dollars(2) } },
    { case: 'Pay', value: { case: 'Cash', value: dollars(3) } },
    { case: 'Pay', value: { case: 'Later' } },
    { case: 'Leave' },
  ];
  for (const move of moves) {
    const bytes: Uint8Array = Move.encode(move);
    assert.deepEqual(Move.decode(bytes), move);
    assert.deepEqual(new MoveRef(bytes).$decode(), move);
    assert.deepEqual(MoveBuf.from(move).$bytes, bytes);
    assert.deepEqual(Move.fromJson(Move.toJson(move)), move);
  }
});

test('builders, muts & validation work across dependencies', (): void => {
  const seat: Seat = makeSeat();
  const built: Uint8Array = Seat.encode({
    place: seat.place,
    path: mapList(seat.path, (point) => point),
    tip: seat.tip,
    currency: seat.currency,
    hand: mapList(seat.hand, (card) => card),
  });
  assert.deepEqual(built, Seat.encode(seat));

  const bytes: Uint8Array = Seat.encode(seat);
  const mut: SeatMut = new SeatMut(bytes);
  mut.place = { x: 10, y: 20 };
  mut.currency = 'Dollar';
  mut.tip = undefined;
  assert.deepEqual(Seat.decode(bytes), {
    place: { x: 10, y: 20 },
    path: seat.path,
    tip: undefined,
    currency: 'Dollar',
    hand: seat.hand,
  });

  const badTip: Uint8Array = Seat.encode(seat);
  badTip[12] = 0;
  assert.throws(() => Seat.decode(badTip), PacketError);
  assert.throws(() => new SeatRef(badTip), PacketError);

  const badHand: Uint8Array = Seat.encode(seat);
  badHand[badHand.length - 2] = 0;
  assert.throws(() => Seat.decode(badHand), PacketError);
  assert.throws(() => new SeatRef(badHand), PacketError);
});

test('services with types of dependencies work over LocalTransport', async (): Promise<void> => {
  const service: DealerService<void> = new DealerService(dealer);
  for (const format of ['binary', 'json'] satisfies Format[]) {
    const client: DealerClient = new DealerClient(new LocalTransport(service, undefined, format));
    const card: Card = { rank: 1, price: dollars(2) };
    assert.deepEqual(await client.deal({ cards: [card] }), card);
    assert.deepEqual(await client.pay(bill(5)), { case: 'Cash', value: dollars(5) });
  }
});

test('a client has the client of a sub-service of a dependency', async (): Promise<void> => {
  const dealers: CasinoClient = new CasinoClient(new LocalTransport(new DealerService(dealer), undefined));
  assert.deepEqual(await dealers.dealer.pay(bill(5)), { case: 'Cash', value: dollars(5) });
  const shufflers: CasinoClient = new CasinoClient(new LocalTransport(new ShufflerService(shuffler), undefined));
  const deck: Deck = { cards: [{ rank: 1, price: dollars(2) }] };
  assert.deepEqual(await shufflers.shuffler.shuffle(deck), deck);
});
