import assert from 'node:assert/strict';
import { test } from 'node:test';
import { LocalTransport, mapList, PacketError, ServiceError } from 'proto-packet';
import { ShufflerService } from 'proto-packet-test-cards/deck';
import {
  CasinoClient,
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

/**
 * Gets an amount in dollars.
 *
 * @param {number} units
 * @returns {import('proto-packet-test-core/money').Amount}
 */
function dollars(units) {
  return { units, currency: 'Dollar' };
}

/**
 * Gets a bill for the `units` of dollars.
 *
 * @param {number} units
 * @returns {import('proto-packet-test-core/money').Bill}
 */
function bill(units) {
  return { amount: dollars(units), note: `bill ${units}` };
}

/**
 * Gets a seat with every field set.
 *
 * @returns {import('proto-packet-test-game/table').Seat}
 */
function makeSeat() {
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

/**
 * Gets a table with every field set.
 *
 * @returns {import('proto-packet-test-game/table').Table}
 */
function makeTable() {
  return {
    seats: [makeSeat()],
    deck: {
      cards: [
        { rank: 1, price: dollars(2) },
        { rank: 3, price: dollars(4) },
      ],
    },
    bills: [bill(1), bill(2)],
    payments: new Map([
      ['Dollar', { case: 'Cash', value: dollars(10) }],
      ['Euro', { case: 'Later' }],
    ]),
    paid: new Set([bill(3), bill(4)]),
    tree: { point: { x: 1, y: 1 }, branches: [{ point: { x: 2, y: 2 }, branches: [] }] },
    boxed: { rank: 5, price: dollars(6) },
  };
}

/** @type {import('proto-packet-test-cards/deck').Shuffler} */
const shuffler = {
  async shuffle(_context, request) {
    return request;
  },
};

/** @type {import('proto-packet-test-game/table').Dealer} */
const dealer = {
  async deal(_context, request) {
    const first = request.cards?.[0];
    if (first === undefined) {
      throw new ServiceError('BadRequest');
    }
    return first;
  },
  async pay(_context, request) {
    if (request.amount === undefined) {
      throw new ServiceError('BadRequest');
    }
    return { case: 'Cash', value: request.amount };
  },
};

test('structs with types of dependencies encode, decode, view & convert to JSON', () => {
  const seat = makeSeat();
  const bytes = Seat.encode(seat);
  const expected = Uint8Array.of(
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

test('optional dependency types & renamed dependency types encode as expected', () => {
  /** @type {import('proto-packet-test-core/shapes').Stride[]} */
  const steps = [{ distance: 1 }, { distance: 2 }];
  /** @type {[import('proto-packet-test-game/table').Round, Uint8Array][]} */
  const cases = [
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
    const bytes = Round.encode(round);
    assert.deepEqual(bytes, expected);
    assert.deepEqual(Round.decode(bytes), round);
    assert.deepEqual(new RoundRef(bytes).$decode(), round);
    assert.deepEqual(RoundBuf.from(round).$bytes, bytes);
    assert.deepEqual(Round.fromJson(Round.toJson(round)), round);
  }
});

test('messages & variants with types of dependencies round-trip', () => {
  /** @type {import('proto-packet-test-game/table').Table[]} */
  const tables = [{}, makeTable()];
  for (const table of tables) {
    const bytes = Table.encode(table);
    assert.deepEqual(Table.decode(bytes), table);
    assert.deepEqual(new TableRef(bytes).$decode(), table);
    assert.deepEqual(TableBuf.from(table).$bytes, bytes);
    assert.deepEqual(Table.fromJson(Table.toJson(table)), table);
  }
  /** @type {import('proto-packet-test-game/table').Move[]} */
  const moves = [
    { case: 'Play', value: { rank: 1, price: dollars(2) } },
    { case: 'Pay', value: { case: 'Cash', value: dollars(3) } },
    { case: 'Pay', value: { case: 'Later' } },
    { case: 'Leave' },
  ];
  for (const move of moves) {
    const bytes = Move.encode(move);
    assert.deepEqual(Move.decode(bytes), move);
    assert.deepEqual(new MoveRef(bytes).$decode(), move);
    assert.deepEqual(MoveBuf.from(move).$bytes, bytes);
    assert.deepEqual(Move.fromJson(Move.toJson(move)), move);
  }
});

test('builders, muts & validation work across dependencies', () => {
  const seat = makeSeat();
  const built = Seat.encode({
    place: seat.place,
    path: mapList(seat.path, (point) => point),
    tip: seat.tip,
    currency: seat.currency,
    hand: mapList(seat.hand, (card) => card),
  });
  assert.deepEqual(built, Seat.encode(seat));

  const bytes = Seat.encode(seat);
  const mut = new SeatMut(bytes);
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

  const badTip = Seat.encode(seat);
  badTip[12] = 0;
  assert.throws(() => Seat.decode(badTip), PacketError);
  assert.throws(() => new SeatRef(badTip), PacketError);

  const badHand = Seat.encode(seat);
  badHand[badHand.length - 2] = 0;
  assert.throws(() => Seat.decode(badHand), PacketError);
  assert.throws(() => new SeatRef(badHand), PacketError);
});

test('services with types of dependencies work over LocalTransport', async () => {
  const service = new DealerService(dealer);
  /** @type {import('proto-packet').Format[]} */
  const formats = ['binary', 'json'];
  for (const format of formats) {
    const client = new DealerClient(new LocalTransport(service, undefined, format));
    const card = { rank: 1, price: dollars(2) };
    assert.deepEqual(await client.deal({ cards: [card] }), card);
    assert.deepEqual(await client.pay(bill(5)), { case: 'Cash', value: dollars(5) });
  }
});

test('a client has the client of a sub-service of a dependency', async () => {
  const dealers = new CasinoClient(new LocalTransport(new DealerService(dealer), undefined));
  assert.deepEqual(await dealers.dealer.pay(bill(5)), { case: 'Cash', value: dollars(5) });
  const shufflers = new CasinoClient(new LocalTransport(new ShufflerService(shuffler), undefined));
  const deck = { cards: [{ rank: 1, price: dollars(2) }] };
  assert.deepEqual(await shufflers.shuffler.shuffle(deck), deck);
});
