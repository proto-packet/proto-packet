#include "tests.h"

#include "test_game.h"

#include <stdlib.h>

static test_core_money_Amount dollars(uint32_t units) {
    test_core_money_Amount amount = {
        .units = units,
        .currency = test_core_money_Currency_Dollar,
    };
    return amount;
}

static test_core_money_Bill bill_of(uint32_t units, const char *note) {
    test_core_money_Bill bill = {0};
    bill.amount.present = true;
    bill.amount.value = dollars(units);
    bill.note.present = true;
    bill.note.value = support_string(note);
    return bill;
}

static void test_dependency_structs(void) {
    test_core_shapes_Point path_items[2] = {
        {.x = 3, .y = 4},
        {.x = 5, .y = 6},
    };
    test_cards_deck_Card hand_items[1] = {
        {.rank = 8, .price = dollars(9)},
    };
    test_game_table_Seat seat = {
        .place = {.x = 1, .y = 2},
        .path = {.data = path_items, .len = 2},
        .tip = {.present = true, .value = dollars(7)},
        .currency = test_core_money_Currency_Euro,
        .hand = {.data = hand_items, .len = 1},
    };
    const uint8_t expected[] = {
        1, 0, 0, 0, 2, 0, 0, 0, 7, 0, 0, 0, 1, 0, 2, 0, 1, 20, 0, 0, 0, 3,
        0, 0, 0, 4, 0, 0, 0, 5, 0, 0, 0, 6, 0, 0, 0, 8, 9, 0,  0, 0, 1, 0,
    };
    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes encoded = {0};
    CHECK_OK(test_game_table_Seat_encode_arena(&seat, &arena, &encoded));
    CHECK(encoded.len == sizeof(expected));
    CHECK(memcmp(encoded.data, expected, sizeof(expected)) == 0);

    test_game_table_Seat decoded = {0};
    CHECK_OK(test_game_table_Seat_decode(encoded.data, encoded.len, &arena, &decoded));
    int order = 1;
    CHECK_OK(test_game_table_Seat_compare(&seat, &decoded, &order));
    CHECK(order == 0);

    support_check_forms(&test_game_table_Seat_type, encoded.data, encoded.len, &seat);

    pp_string json = {0};
    CHECK_OK(test_game_table_Seat_write_json_arena(&seat, &arena, &json));
    test_game_table_Seat from_json = {0};
    CHECK_OK(test_game_table_Seat_read_json(json.data, json.len, &arena, &from_json));
    order = 1;
    CHECK_OK(test_game_table_Seat_compare(&seat, &from_json, &order));
    CHECK(order == 0);

    // Edit in place via Mut
    uint8_t *copy = support_alloc(encoded.len);
    memcpy(copy, encoded.data, encoded.len);
    test_game_table_SeatMut mut = {0};
    CHECK_OK(test_game_table_SeatMut_new(copy, encoded.len, &mut));
    test_core_shapes_Point moved = {.x = 10, .y = 20};
    CHECK_OK(test_game_table_SeatMut_set_place(mut, &moved));
    CHECK_OK(test_game_table_SeatMut_set_currency(mut, test_core_money_Currency_Dollar));
    CHECK_OK(test_game_table_SeatMut_set_tip(mut, NULL));
    test_game_table_Seat edited = {0};
    CHECK_OK(test_game_table_Seat_decode(copy, encoded.len, &arena, &edited));
    CHECK(edited.place.x == 10 && edited.place.y == 20);
    CHECK(edited.currency == test_core_money_Currency_Dollar);
    CHECK(!edited.tip.present);

    // Invalid bytes: zero enum tag in direct and transitive dependencies
    memcpy(copy, encoded.data, encoded.len);
    copy[12] = 0;
    CHECK_ERROR(
        test_game_table_Seat_decode(copy, encoded.len, &arena, &decoded),
        PP_ERROR_INVALID_ENUM
    );
    memcpy(copy, encoded.data, encoded.len);
    copy[encoded.len - 2] = 0;
    CHECK_ERROR(
        test_game_table_Seat_decode(copy, encoded.len, &arena, &decoded),
        PP_ERROR_INVALID_ENUM
    );

    free(copy);
    pp_arena_free(&arena);
}

static void test_dependency_optionals(void) {
    test_game_table_Round empty = {
        .stake = {.present = false},
        .steps = {{.distance = 1}, {.distance = 2}},
        .currency = {.present = false},
        .payment = {.present = false},
    };
    test_game_table_Round full = {
        .stake = {.present = true, .value = {.amount = dollars(3)}},
        .steps = {{.distance = 1}, {.distance = 2}},
        .currency = {.present = true, .value = test_core_money_Currency_Euro},
        .payment = {.present = true, .value = {.tag = test_core_money_Payment_Later}},
    };
    const uint8_t empty_bytes[] = {0, 0, 0, 0, 0, 0, 1, 2, 0, 0, 0};
    const uint8_t full_bytes[] = {3, 0, 0, 0, 1, 0, 1, 2, 2, 0, 1, 2, 0};

    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes encoded = {0};
    CHECK_OK(test_game_table_Round_encode_arena(&empty, &arena, &encoded));
    CHECK(encoded.len == sizeof(empty_bytes));
    CHECK(memcmp(encoded.data, empty_bytes, sizeof(empty_bytes)) == 0);
    support_check_forms(&test_game_table_Round_type, encoded.data, encoded.len, &empty);

    CHECK_OK(test_game_table_Round_encode_arena(&full, &arena, &encoded));
    CHECK(encoded.len == sizeof(full_bytes));
    CHECK(memcmp(encoded.data, full_bytes, sizeof(full_bytes)) == 0);
    support_check_forms(&test_game_table_Round_type, encoded.data, encoded.len, &full);
    pp_arena_free(&arena);
}

static void test_dependency_messages_and_variants(void) {
    test_cards_deck_Card card = {.rank = 5, .price = dollars(6)};
    test_core_money_Bill bills[2] = {bill_of(2, "bill 2"), bill_of(1, "bill 1")};
    test_core_shapes_Tree child = {.point = {.x = 2, .y = 2}};
    test_core_shapes_Tree tree = {
        .point = {.x = 1, .y = 1},
        .branches = {.data = &child, .len = 1},
    };
    test_game_table_Table table = {0};
    table.bills.present = true;
    table.bills.value.data = bills;
    table.bills.value.len = 2;
    table.tree.present = true;
    table.tree.value = tree;
    table.boxed = &card;

    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes encoded = {0};
    CHECK_OK(test_game_table_Table_encode_arena(&table, &arena, &encoded));
    test_game_table_Table decoded = {0};
    CHECK_OK(test_game_table_Table_decode(encoded.data, encoded.len, &arena, &decoded));
    int order = 1;
    CHECK_OK(test_game_table_Table_compare(&table, &decoded, &order));
    CHECK(order == 0);
    support_check_forms(&test_game_table_Table_type, encoded.data, encoded.len, &table);

    test_game_table_Move moves[3] = {
        {.tag = test_game_table_Move_Play, .play = {.rank = 1, .price = dollars(2)}},
        {
            .tag = test_game_table_Move_Pay,
            .pay = {.tag = test_core_money_Payment_Cash, .cash = dollars(3)},
        },
        {.tag = test_game_table_Move_Leave},
    };
    for (size_t i = 0; i < 3; i++) {
        CHECK_OK(test_game_table_Move_encode_arena(&moves[i], &arena, &encoded));
        test_game_table_Move decoded_move = {0};
        CHECK_OK(test_game_table_Move_decode(encoded.data, encoded.len, &arena, &decoded_move));
        order = 1;
        CHECK_OK(test_game_table_Move_compare(&moves[i], &decoded_move, &order));
        CHECK(order == 0);
        support_check_forms(&test_game_table_Move_type, encoded.data, encoded.len, &moves[i]);
    }
    pp_arena_free(&arena);
}

static pp_error dealer_deal(
    void *state,
    void *context,
    const test_cards_deck_Deck *request,
    pp_arena *arena,
    test_cards_deck_Card *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)arena;
    if (!request->cards.present || request->cards.value.len == 0) {
        return pp_service_fail(error, PP_REASON_BAD_REQUEST, NULL);
    }
    *response = request->cards.value.data[0];
    return PP_OK;
}

static pp_error dealer_pay(
    void *state,
    void *context,
    const test_core_money_Bill *request,
    pp_arena *arena,
    test_core_money_Payment *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)arena;
    if (!request->amount.present) {
        return pp_service_fail(error, PP_REASON_BAD_REQUEST, NULL);
    }
    response->tag = test_core_money_Payment_Cash;
    response->cash = request->amount.value;
    return PP_OK;
}

/** Leaves the deck as it is. */
static pp_error shuffler_shuffle(
    void *state,
    void *context,
    const test_cards_deck_Deck *request,
    pp_arena *arena,
    test_cards_deck_Deck *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)arena;
    (void)error;
    *response = *request;
    return PP_OK;
}

static void test_dependency_sub_services(void) {
    test_cards_deck_Shuffler shuffler = {.state = NULL, .shuffle = shuffler_shuffle};
    pp_local_transport local = {
        .service = test_cards_deck_Shuffler_service(&shuffler),
        .context = NULL,
        .format = PP_FORMAT_BINARY,
    };
    test_game_table_CasinoClient casino = {.transport = pp_local_transport_get(&local)};
    test_cards_deck_ShufflerClient client = test_game_table_CasinoClient_shuffler(&casino);
    pp_arena arena;
    pp_arena_init(&arena);

    test_cards_deck_Card card = {.rank = 1, .price = dollars(2)};
    test_cards_deck_Deck deck = {0};
    deck.cards.present = true;
    deck.cards.value.data = &card;
    deck.cards.value.len = 1;
    test_cards_deck_Deck shuffled = {0};
    pp_client_error err = {0};
    CHECK_OK(test_cards_deck_ShufflerClient_shuffle(&client, &deck, &arena, &shuffled, &err));
    int order = 1;
    CHECK_OK(test_cards_deck_Deck_compare(&deck, &shuffled, &order));
    CHECK(order == 0);
    pp_arena_free(&arena);
}

static void test_dependency_services(void) {
    test_game_table_Dealer dealer = {
        .state = NULL,
        .deal = dealer_deal,
        .pay = dealer_pay,
    };
    pp_service service = test_game_table_Dealer_service(&dealer);
    const pp_format formats[2] = {PP_FORMAT_BINARY, PP_FORMAT_JSON};
    for (size_t i = 0; i < 2; i++) {
        pp_local_transport local = {
            .service = service,
            .context = NULL,
            .format = formats[i],
        };
        pp_transport transport = pp_local_transport_get(&local);
        test_game_table_DealerClient client = {.transport = transport};
        pp_arena arena;
        pp_arena_init(&arena);

        test_cards_deck_Card card = {.rank = 1, .price = dollars(2)};
        test_cards_deck_Deck deck = {0};
        deck.cards.present = true;
        deck.cards.value.data = &card;
        deck.cards.value.len = 1;
        test_cards_deck_Card dealt = {0};
        pp_client_error err = {0};
        CHECK(test_game_table_DealerClient_deal(&client, &deck, &arena, &dealt, &err) == PP_OK);
        int order = 1;
        CHECK_OK(test_cards_deck_Card_compare(&card, &dealt, &order));
        CHECK(order == 0);

        test_core_money_Bill bill = bill_of(5, "bill 5");
        test_core_money_Payment paid = {0};
        CHECK(test_game_table_DealerClient_pay(&client, &bill, &arena, &paid, &err) == PP_OK);
        CHECK(paid.tag == test_core_money_Payment_Cash);
        CHECK(paid.cash.units == 5 && paid.cash.currency == test_core_money_Currency_Dollar);
        pp_arena_free(&arena);
    }
}

const test_case dependency_tests[] = {
    {"structs", test_dependency_structs},
    {"optionals", test_dependency_optionals},
    {"messages_and_variants", test_dependency_messages_and_variants},
    {"services", test_dependency_services},
    {"sub_services", test_dependency_sub_services},
};

const size_t dependency_test_count = sizeof(dependency_tests) / sizeof(dependency_tests[0]);
