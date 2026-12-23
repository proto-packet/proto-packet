#include <array>
#include <cstdint>
#include <string>
#include <variant>
#include <vector>

#include <proto_packet/service.hpp>
#include <test/cards/deck/card.hpp>
#include <test/cards/deck/deck.hpp>
#include <test/core/money/amount.hpp>
#include <test/core/money/bill.hpp>
#include <test/core/money/currency.hpp>
#include <test/core/money/payment.hpp>
#include <test/core/shapes/point.hpp>
#include <test/core/shapes/stride.hpp>
#include <test/core/shapes/trail.hpp>
#include <test/core/shapes/tree.hpp>
#include <test/game/table/casino.hpp>
#include <test/game/table/chain.hpp>
#include <test/game/table/dealer.hpp>
#include <test/game/table/move.hpp>
#include <test/game/table/round.hpp>
#include <test/game/table/seat.hpp>
#include <test/game/table/stake.hpp>
#include <test/game/table/table.hpp>

#include "test.hpp"

namespace {

using test::cards::deck::Card;
using test::cards::deck::Deck;
using test::cards::deck::ShufflerService;
using test::core::money::Amount;
using test::core::money::Bill;
using test::core::money::BillBuilder;
using test::core::money::Currency;
using test::core::money::Payment;
using test::core::shapes::Point;
using test::core::shapes::Stride;
using test::core::shapes::Trail;
using test::core::shapes::Tree;
using test::game::table::CasinoClient;
using test::game::table::Chain;
using test::game::table::ChainRef;
using test::game::table::Dealer;
using test::game::table::DealerClient;
using test::game::table::DealerService;
using test::game::table::Move;
using test::game::table::MoveBuf;
using test::game::table::MoveRef;
using test::game::table::Round;
using test::game::table::RoundBuf;
using test::game::table::RoundRef;
using test::game::table::Seat;
using test::game::table::SeatBuf;
using test::game::table::SeatBuilder;
using test::game::table::SeatMut;
using test::game::table::SeatRef;
using test::game::table::Stake;
using test::game::table::Table;
using test::game::table::TableBuf;
using test::game::table::TableBuilder;
using test::game::table::TableRef;

Amount dollars(std::uint32_t units) {
    return Amount{.units = units, .currency = Currency::Dollar};
}

Bill bill_of(std::uint32_t units) {
    Bill bill;
    bill.amount = dollars(units);
    bill.note = "bill " + std::to_string(units);
    return bill;
}

Seat make_seat() {
    return Seat{
        .place = Point{.x = 1, .y = 2},
        .path = {Point{.x = 3, .y = 4}, Point{.x = 5, .y = 6}},
        .tip = dollars(7),
        .currency = Currency::Euro,
        .hand = {Card{.rank = 8, .price = dollars(9)}},
    };
}

Table make_table() {
    Deck deck;
    deck.cards = {Card{.rank = 1, .price = dollars(2)}};
    deck.prices = proto_packet::Map<Currency, Amount>{{Currency::Dollar, dollars(3)}};

    proto_packet::Map<Currency, Payment> payments;
    payments.emplace(Currency::Dollar, Payment{Payment::Cash{.value = dollars(4)}});
    payments.emplace(Currency::Euro, Payment{Payment::Later{}});

    Table table;
    table.seats = {make_seat(), make_seat()};
    table.deck = std::move(deck);
    table.bills = {bill_of(2), bill_of(1)};
    table.payments = std::move(payments);
    table.paid = proto_packet::Set<Bill>{bill_of(3), bill_of(4)};
    table.tree = Tree{
        .point = Point{.x = 1, .y = 1},
        .branches = {Tree{.point = Point{.x = 2, .y = 2}, .branches = {}}},
    };
    table.boxed = proto_packet::Box<Card>(Card{.rank = 5, .price = dollars(6)});
    return table;
}

Chain make_chain(int count, Chain last) {
    Chain value = std::move(last);
    for (int index = 1; index < count; ++index) {
        value = Chain{.next = proto_packet::Box<Chain>(std::move(value)), .trail = std::nullopt};
    }
    return value;
}

class TestDealer final : public Dealer<> {
public:
    proto_packet::ServiceResult<Card> deal(const std::monostate&, Deck request) override {
        if (!request.cards.has_value() || request.cards->empty()) {
            return proto_packet::ServiceErrorReason::BadRequest;
        }
        return request.cards->at(0);
    }

    proto_packet::ServiceResult<Payment> pay(const std::monostate&, Bill request) override {
        if (!request.amount.has_value()) {
            return proto_packet::ServiceErrorReason::BadRequest;
        }
        return Payment{Payment::Cash{.value = *request.amount}};
    }
};

/// The shuffler of the tests, which leaves a deck as it is.
class TestShuffler final : public test::cards::deck::Shuffler<> {
public:
    proto_packet::ServiceResult<Deck> shuffle(const std::monostate&, Deck request) override {
        return request;
    }
};

} // namespace

TEST(dependencies_structs) {
    const Seat seat = make_seat();
    const std::vector<std::uint8_t> bytes = *proto_packet::encode(seat);
    const std::vector<std::uint8_t> expected = {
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
    };
    CHECK_EQ(bytes, expected);
    CHECK(*proto_packet::decode<Seat>(bytes) == seat);
    CHECK(SeatRef::from_bytes(bytes)->decode() == seat);
    const proto_packet::Result<SeatBuf> buf = SeatBuf::from(seat);
    CHECK_EQ(std::vector<std::uint8_t>(buf->bytes().begin(), buf->bytes().end()), bytes);
    CHECK(*proto_packet::from_json<Seat>(*proto_packet::to_json(seat)) == seat);
}

TEST(dependencies_optionals) {
    const std::array<Stride, 2> steps = {Stride{.distance = 1}, Stride{.distance = 2}};
    const Round empty{.stake = std::nullopt, .steps = steps, .currency = std::nullopt, .payment = std::nullopt};
    const Round full{
        .stake = Stake{.amount = dollars(3)},
        .steps = steps,
        .currency = Currency::Euro,
        .payment = Payment{Payment::Later{}},
    };
    const std::vector<std::uint8_t> empty_bytes = {0, 0, 0, 0, 0, 0, 1, 2, 0, 0, 0};
    const std::vector<std::uint8_t> full_bytes = {3, 0, 0, 0, 1, 0, 1, 2, 2, 0, 1, 2, 0};
    for (const auto& [round, want] :
         std::array<std::pair<Round, std::vector<std::uint8_t>>, 2>{{{empty, empty_bytes}, {full, full_bytes}}}) {
        const std::vector<std::uint8_t> bytes = *proto_packet::encode(round);
        CHECK_EQ(bytes, want);
        CHECK(*proto_packet::decode<Round>(bytes) == round);
        CHECK(RoundRef::from_bytes(bytes)->decode() == round);
        const proto_packet::Result<RoundBuf> buf = RoundBuf::from(round);
        CHECK_EQ(std::vector<std::uint8_t>(buf->bytes().begin(), buf->bytes().end()), bytes);
        CHECK(*proto_packet::from_json<Round>(*proto_packet::to_json(round)) == round);
    }
}

TEST(dependencies_messages_and_variants) {
    for (const Table& table : std::array<Table, 2>{{Table{}, make_table()}}) {
        const std::vector<std::uint8_t> bytes = *proto_packet::encode(table);
        CHECK(*proto_packet::decode<Table>(bytes) == table);
        CHECK(TableRef::from_bytes(bytes)->decode() == table);
        const proto_packet::Result<TableBuf> buf = TableBuf::from(table);
        CHECK_EQ(std::vector<std::uint8_t>(buf->bytes().begin(), buf->bytes().end()), bytes);
        CHECK(*proto_packet::from_json<Table>(*proto_packet::to_json(table)) == table);
    }

    const std::array<Move, 4> moves = {
        Move{Move::Play{.value = Card{.rank = 1, .price = dollars(2)}}},
        Move{Move::Pay{.value = Payment{Payment::Cash{.value = dollars(3)}}}},
        Move{Move::Pay{.value = Payment{Payment::Later{}}}},
        Move{Move::Leave{}},
    };
    for (const Move& move : moves) {
        const std::vector<std::uint8_t> bytes = *proto_packet::encode(move);
        CHECK(*proto_packet::decode<Move>(bytes) == move);
        CHECK(MoveRef::from_bytes(bytes)->decode() == move);
        const proto_packet::Result<MoveBuf> buf = MoveBuf::from(move);
        CHECK_EQ(std::vector<std::uint8_t>(buf->bytes().begin(), buf->bytes().end()), bytes);
        CHECK(*proto_packet::from_json<Move>(*proto_packet::to_json(move)) == move);
    }
}

TEST(dependencies_builders_and_edits) {
    const Seat seat = make_seat();
    const SeatBuilder builder{
        .place = seat.place,
        .path = proto_packet::build::List<Point>(seat.path),
        .tip = seat.tip,
        .currency = seat.currency,
        .hand = proto_packet::build::List<Card>(seat.hand),
    };
    CHECK_EQ(*proto_packet::build::encode<Seat>(builder), *proto_packet::encode(seat));

    const std::array<BillBuilder, 1> bills = {BillBuilder{.amount = dollars(1), .note = "bill 1"}};
    TableBuilder table_builder;
    table_builder.bills = proto_packet::build::List<BillBuilder>(bills);
    const std::vector<std::uint8_t> built = *proto_packet::build::encode<Table>(table_builder);
    Table want_table;
    want_table.bills = {bill_of(1)};
    CHECK(*proto_packet::decode<Table>(built) == want_table);

    std::vector<std::uint8_t> bytes = *proto_packet::encode(seat);
    SeatMut mut = *SeatMut::from_bytes(bytes);
    CHECK_EQ(mut.set_place(Point{.x = 10, .y = 20}), proto_packet::Error::None);
    CHECK_EQ(mut.set_currency(Currency::Dollar), proto_packet::Error::None);
    mut.clear_tip();
    Seat expected = make_seat();
    expected.place = Point{.x = 10, .y = 20};
    expected.currency = Currency::Dollar;
    expected.tip = std::nullopt;
    CHECK(*proto_packet::decode<Seat>(bytes) == expected);

    std::vector<std::uint8_t> tip = *proto_packet::encode(seat);
    tip[12] = 0;
    CHECK(!proto_packet::decode<Seat>(tip).has_value());
    CHECK(!SeatRef::from_bytes(tip).has_value());

    std::vector<std::uint8_t> hand = *proto_packet::encode(seat);
    hand[hand.size() - 2] = 0;
    CHECK(!proto_packet::decode<Seat>(hand).has_value());
    CHECK(!SeatRef::from_bytes(hand).has_value());
}

TEST(dependencies_empty_list_at_last_level) {
    const Chain ok_chain = make_chain(63, Chain{.next = std::nullopt, .trail = Trail{.points = {}}});
    const proto_packet::Result<std::vector<std::uint8_t>> encoded = proto_packet::encode(ok_chain);
    CHECK_OK(encoded);
    CHECK(*proto_packet::decode<Chain>(*encoded) == ok_chain);
    CHECK(ChainRef::from_bytes(*encoded)->decode() == ok_chain);

    const Chain too_deep_element =
        make_chain(63, Chain{.next = std::nullopt, .trail = Trail{.points = {Point{.x = 1, .y = 2}}}});
    CHECK_ERROR(proto_packet::encode(too_deep_element), proto_packet::Error::NestedTooDeep);

    const Chain too_deep_trail =
        make_chain(64, Chain{.next = std::nullopt, .trail = Trail{.points = {}}});
    CHECK_ERROR(proto_packet::encode(too_deep_trail), proto_packet::Error::NestedTooDeep);
}

TEST(dependencies_sub_services) {
    TestDealer dealer;
    const DealerService dealer_service(dealer);
    const proto_packet::LocalTransport dealer_transport(dealer_service, std::monostate{});
    const Payment paid = *CasinoClient(dealer_transport).dealer().pay(bill_of(5));
    CHECK(paid == Payment{Payment::Cash{.value = dollars(5)}});

    // a sub-service of a dependency
    TestShuffler shuffler;
    const ShufflerService shuffler_service(shuffler);
    const proto_packet::LocalTransport shuffler_transport(shuffler_service, std::monostate{});
    Deck deck;
    deck.cards = {Card{.rank = 1, .price = dollars(2)}};
    CHECK(*CasinoClient(shuffler_transport).shuffler().shuffle(deck) == deck);
}

TEST(dependencies_services) {
    TestDealer dealer;
    const DealerService service(dealer);
    for (const proto_packet::Format format : {proto_packet::Format::Binary, proto_packet::Format::Json}) {
        const proto_packet::LocalTransport transport(service, std::monostate{}, format);
        const DealerClient client(transport);
        const Card card{.rank = 1, .price = dollars(2)};
        Deck deck;
        deck.cards = {card};
        CHECK(*client.deal(deck) == card);
        CHECK(*client.pay(bill_of(5)) == Payment{Payment::Cash{.value = dollars(5)}});
    }
}
