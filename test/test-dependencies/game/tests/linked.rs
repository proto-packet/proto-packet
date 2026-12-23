//! Tests of the types of a project with the types of its dependencies.

use cards::deck::{Card, Deck, DeckRef, Shuffler, ShufflerService};
use core::money::{Amount, Bill, BillBuilder, Currency, Payment};
use core::shapes::{Point, Stride, Trail, Tree};
use proto_packet::io::{Element, ListRef, MAX_NESTED_LEVELS, Source};
use proto_packet::service::{Format, LocalTransport, ServiceError};
use proto_packet::{Error, message};
use proto_packet_test_game::table::{
    CasinoClient, Chain, ChainBuf, ChainRef, ChainView, Dealer, DealerClient, DealerService, Move,
    MoveBuf, MoveRef, MoveView, Round, RoundBuf, RoundRef, RoundView, Seat, SeatBuf, SeatBuilder,
    SeatMut, SeatRef, SeatView, Segment, SegmentBuf, SegmentRef, SegmentView, Stake, Table,
    TableBuf, TableBuilder, TableRef, TableView,
};
use std::collections::{BTreeMap, BTreeSet};

/// Checks that every form of the `value` agrees on its bytes, and that its JSON is read back.
macro_rules! check_forms {
    ($value:expr, $native:ident, $ref:ident, $buf:ident, $view:ident) => {{
        let value: &$native = $value;
        let bytes: Vec<u8> = value.encode_to_vec().unwrap();
        assert_eq!(bytes.len(), value.encoded_len().unwrap());
        assert_eq!(&$native::decode_from_slice(&bytes).unwrap(), value);

        let encoded: $ref<'_> = $ref::new(&bytes).unwrap();
        assert_eq!(*value, encoded);
        assert_eq!(&encoded.decode(), value);

        let buf: $buf = $buf::try_from(value).unwrap();
        assert_eq!(buf.as_bytes(), bytes.as_slice());
        assert_eq!($view::from(value), $view::from(encoded));
        assert_eq!($view::from(encoded).encode_to_vec().unwrap(), bytes);

        let json: String = serde_json::to_string(value).unwrap();
        assert_eq!(&serde_json::from_str::<$native>(&json).unwrap(), value);

        for len in 0..bytes.len() {
            assert_ne!(
                $native::decode_from_slice(&bytes[..len]).as_ref(),
                Ok(value)
            );
        }
        bytes
    }};
}

/// Creates an amount of dollars.
fn dollars(units: u32) -> Amount {
    Amount::new(units, Currency::Dollar)
}

/// Creates a bill of the `units`.
fn bill(units: u32) -> Bill {
    Bill::default()
        .with_amount(Some(dollars(units)))
        .with_note(Some(format!("bill {units}")))
}

/// Creates a seat with every field.
fn seat() -> Seat {
    Seat::new(
        Point::new(1, 2),
        vec![Point::new(3, 4), Point::new(5, 6)],
        Some(dollars(7)),
        Currency::Euro,
        vec![Card::new(8, dollars(9))],
    )
}

/// Creates a table with every field.
fn table() -> Table {
    let deck: Deck = Deck::default()
        .with_cards(Some(vec![Card::new(1, dollars(2))]))
        .with_prices(Some(BTreeMap::from([(Currency::Dollar, dollars(3))])));
    let tree: Tree = Tree::new(
        Point::new(1, 1),
        vec![Tree::new(Point::new(2, 2), Vec::default())],
    );
    Table::default()
        .with_seats(Some(vec![seat(), seat()]))
        .with_deck(Some(deck))
        .with_bills(Some(vec![bill(2), bill(1)]))
        .with_payments(Some(BTreeMap::from([
            (Currency::Dollar, Payment::Cash(dollars(4))),
            (Currency::Euro, Payment::Later),
        ])))
        .with_paid(Some(BTreeSet::from([bill(3), bill(4)])))
        .with_tree(Some(tree))
        .with_boxed(Some(Box::new(Card::new(5, dollars(6)))))
}

#[test]
fn structs() {
    let bytes: Vec<u8> = check_forms!(&seat(), Seat, SeatRef, SeatBuf, SeatView);
    #[rustfmt::skip]
    let expected: Vec<u8> = vec![
        1, 0, 0, 0, 2, 0, 0, 0, // the place
        7, 0, 0, 0, 1, 0, // the tip
        2, 0, // the currency
        1, // the presence of the tip
        20, 0, 0, 0, // the end of the path
        3, 0, 0, 0, 4, 0, 0, 0, 5, 0, 0, 0, 6, 0, 0, 0, // the path
        8, 9, 0, 0, 0, 1, 0, // the hand
    ];
    assert_eq!(bytes, expected);
}

#[test]
fn optionals() {
    let steps: [Stride; 2] = [Stride::new(1), Stride::new(2)];
    let empty: Round = Round::new(None, steps, None, None);
    let bytes: Vec<u8> = check_forms!(&empty, Round, RoundRef, RoundBuf, RoundView);
    assert_eq!(bytes, [0, 0, 0, 0, 0, 0, 1, 2, 0, 0, 0]);

    let full: Round = Round::new(
        Some(Stake::new(dollars(3))),
        steps,
        Some(Currency::Euro),
        Some(Payment::Later),
    );
    let bytes: Vec<u8> = check_forms!(&full, Round, RoundRef, RoundBuf, RoundView);
    assert_eq!(bytes, [3, 0, 0, 0, 1, 0, 1, 2, 2, 0, 1, 2, 0]);
}

#[test]
fn messages() {
    check_forms!(&Table::default(), Table, TableRef, TableBuf, TableView);
    check_forms!(&table(), Table, TableRef, TableBuf, TableView);
}

#[test]
fn variants() {
    let moves: [Move; 4] = [
        Move::Play(Card::new(1, dollars(2))),
        Move::Pay(Payment::Cash(dollars(3))),
        Move::Pay(Payment::Later),
        Move::Leave,
    ];
    for value in &moves {
        check_forms!(value, Move, MoveRef, MoveBuf, MoveView);
    }
}

#[test]
fn builders() {
    let seat: Seat = seat();
    let builder: SeatBuilder<'_> = SeatBuilder {
        place: Point::new(1, 2),
        path: seat.path().into(),
        tip: seat.tip().copied(),
        currency: Currency::Euro,
        hand: seat.hand().into(),
    };
    assert_eq!(
        builder.encode_to_vec().unwrap(),
        seat.encode_to_vec().unwrap()
    );

    let note: String = "bill 1".to_string();
    let bills: [BillBuilder<'_>; 1] = [message!(BillBuilder {
        amount: dollars(1),
        note: note.as_str(),
    })];
    let built: Vec<u8> = message!(TableBuilder {
        bills: bills.as_slice().into(),
    })
    .encode_to_vec()
    .unwrap();
    let expected: Table = Table::default().with_bills(Some(vec![bill(1)]));
    assert_eq!(Table::decode_from_slice(&built).unwrap(), expected);
}

#[test]
fn edits_in_place() {
    let mut bytes: Vec<u8> = seat().encode_to_vec().unwrap();
    let mut encoded: SeatMut<'_> = SeatMut::new(&mut bytes).unwrap();
    encoded.set_place(&Point::new(10, 20));
    encoded.set_currency(Currency::Dollar);
    let expected: Seat = seat()
        .with_place(Point::new(10, 20))
        .with_currency(Currency::Dollar);
    assert_eq!(Seat::decode_from_slice(&bytes).unwrap(), expected);
}

#[test]
fn invalid_bytes() {
    // the currency of the tip is zero, which a dependency checks
    let mut bytes: Vec<u8> = seat().encode_to_vec().unwrap();
    bytes[12] = 0;
    assert!(Seat::decode_from_slice(&bytes).is_err());

    // the currency of the card in the hand is zero, which a dependency of a dependency checks
    let mut bytes: Vec<u8> = seat().encode_to_vec().unwrap();
    let currency: usize = bytes.len() - 2;
    bytes[currency] = 0;
    assert!(Seat::decode_from_slice(&bytes).is_err());
}

/// The dealer of the tests.
struct TestDealer;

impl Dealer for TestDealer {
    type Context = ();

    async fn deal(&self, _context: &(), request: Deck) -> Result<Card, ServiceError> {
        Ok(request.cards().unwrap()[0])
    }

    async fn pay(&self, _context: &(), request: Bill) -> Result<Payment, ServiceError> {
        Ok(Payment::Cash(*request.amount().unwrap()))
    }
}

/// The shuffler of the tests, which leaves a deck as it is.
struct TestShuffler;

impl Shuffler for TestShuffler {
    type Context = ();

    async fn shuffle(&self, _context: &(), request: Deck) -> Result<Deck, ServiceError> {
        Ok(request)
    }
}

/// Runs a `future` that never waits.
fn run<F>(future: F) -> F::Output
where
    F: Future,
{
    let mut future = std::pin::pin!(future);
    let mut context: std::task::Context<'_> =
        std::task::Context::from_waker(std::task::Waker::noop());
    match future.as_mut().poll(&mut context) {
        std::task::Poll::Ready(output) => output,
        std::task::Poll::Pending => panic!("the future waits"),
    }
}

#[test]
fn plain_structs_with_dependency() {
    const {
        assert!(<Point as Element>::IS_PLAIN);
        assert!(<Stride as Element>::IS_PLAIN);
        assert!(<Segment as Element>::IS_PLAIN);
        assert!(!<Stake as Element>::IS_PLAIN);
        assert!(std::mem::size_of::<Segment>() == 16);
    }

    let segments: Vec<Segment> = vec![
        Segment::new(Point::new(1, 2), Point::new(3, 4)),
        Segment::new(Point::new(5, 6), Point::new(7, 8)),
    ];
    for segment in &segments {
        check_forms!(segment, Segment, SegmentRef, SegmentBuf, SegmentView);
    }
    let len: usize = segments.as_slice().source_len().unwrap();
    let mut bytes: Vec<u8> = vec![0; len];
    let written: usize = unsafe { segments.as_slice().encode_source_unchecked(&mut bytes) };
    assert_eq!(written, 32);
    let list: ListRef<'_, Segment> = ListRef::new(&bytes).unwrap();
    assert_eq!(list.decode(), segments);
}

/// Creates a chain of `count` links, ending in `last`.
fn chain(count: usize, last: Chain) -> Chain {
    let mut value: Chain = last;
    for _ in 1..count {
        value = Chain::new(Some(Box::new(value)), None);
    }
    value
}

#[test]
fn empty_list_of_dependency_structs_at_last_level() {
    // a 63-link chain holding a Trail with an empty list of Points has 64 levels
    let last_ok: Chain = chain(
        MAX_NESTED_LEVELS - 1,
        Chain::new(None, Some(Trail::new(Vec::default()))),
    );
    check_forms!(&last_ok, Chain, ChainRef, ChainBuf, ChainView);

    // adding a Point inside Trail pushes the nesting to 65 levels
    let too_deep_element: Chain = chain(
        MAX_NESTED_LEVELS - 1,
        Chain::new(None, Some(Trail::new(vec![Point::new(1, 2)]))),
    );
    assert_eq!(too_deep_element.encoded_len(), Err(Error::NestedTooDeep));
    assert_eq!(too_deep_element.encode_to_vec(), Err(Error::NestedTooDeep));

    // putting even an empty Trail at level 65 fails
    let too_deep_trail: Chain = chain(
        MAX_NESTED_LEVELS,
        Chain::new(None, Some(Trail::new(Vec::default()))),
    );
    assert_eq!(too_deep_trail.encoded_len(), Err(Error::NestedTooDeep));

    // a non-exact message of a dependency (Deck) with an empty list fits in 1 level
    let empty_deck: Deck = Deck::default().with_cards(Some(Vec::default()));
    assert!(empty_deck.source_len_nested(1).is_ok());
    let empty_bytes: Vec<u8> = empty_deck.encode_to_vec().unwrap();
    assert!(DeckRef::validate_nested(&empty_bytes, 1).is_ok());
    assert_eq!(
        DeckRef::validate_nested(&empty_bytes, 0),
        Err(Error::NestedTooDeep)
    );

    let full_deck: Deck = Deck::default().with_cards(Some(vec![Card::new(1, dollars(2))]));
    assert!(full_deck.source_len_nested(3).is_ok());
    assert_eq!(full_deck.source_len_nested(2), Err(Error::NestedTooDeep));
    let full_bytes: Vec<u8> = full_deck.encode_to_vec().unwrap();
    assert!(DeckRef::validate_nested(&full_bytes, 3).is_ok());
    assert_eq!(
        DeckRef::validate_nested(&full_bytes, 2),
        Err(Error::NestedTooDeep)
    );
}

#[test]
fn services() {
    for format in [Format::Binary, Format::Json] {
        let transport = LocalTransport::new(DealerService::new(TestDealer), ()).with_format(format);
        let client: DealerClient<_> = DealerClient::new(transport);
        let deck: Deck = Deck::default().with_cards(Some(vec![Card::new(1, dollars(2))]));
        assert_eq!(run(client.deal(&deck)).unwrap(), Card::new(1, dollars(2)));
        assert_eq!(
            run(client.pay(&bill(5))).unwrap(),
            Payment::Cash(dollars(5))
        );
    }
}

#[test]
fn sub_services() {
    let dealer = LocalTransport::new(DealerService::new(TestDealer), ());
    let casino: CasinoClient<_> = CasinoClient::new(dealer);
    let paid: Payment = run(casino.dealer().pay(&bill(5))).unwrap();
    assert_eq!(paid, Payment::Cash(dollars(5)));

    // a sub-service of a dependency
    let shuffler = LocalTransport::new(ShufflerService::new(TestShuffler), ());
    let casino: CasinoClient<_> = CasinoClient::new(shuffler);
    let deck: Deck = Deck::default().with_cards(Some(vec![Card::new(1, dollars(2))]));
    assert_eq!(run(casino.shuffler().shuffle(&deck)).unwrap(), deck);
}
