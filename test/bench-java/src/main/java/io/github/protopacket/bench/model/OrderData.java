package io.github.protopacket.bench.model;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;
import java.util.SortedMap;
import java.util.TreeMap;

/**
 * An order, which is a document with nested records, a list, a map, an enum and a variant.
 *
 * @param id the ID
 * @param customer the customer
 * @param items the line items
 * @param attributes the attributes
 * @param status the tag number of the status
 * @param payment the card it is paid with
 * @param created when it was created, in milliseconds
 * @param notes the notes
 */
public record OrderData(
        long id,
        Customer customer,
        List<LineItem> items,
        SortedMap<String, String> attributes,
        int status,
        Card payment,
        long created,
        String notes)
        implements Dataset {

    /** The key of the attribute that the {@code readOne} measurement reads. */
    public static final String READ_KEY = "priority";

    /** The words of the descriptions of the line items. */
    private static final String[] WORDS = {
        "organic",
        "cotton",
        "shirt",
        "large",
        "blue",
        "stainless",
        "steel",
        "bottle",
        "wireless",
        "charger",
        "notebook",
        "ruled",
    };

    /**
     * An address.
     *
     * @param street the street
     * @param city the city
     * @param zip the ZIP code
     * @param country the country
     */
    public record Address(String street, String city, String zip, String country) {}

    /**
     * A customer.
     *
     * @param id the ID
     * @param name the name
     * @param email the email address
     * @param address the address
     */
    public record Customer(long id, String name, String email, Address address) {}

    /**
     * A line item.
     *
     * @param sku the SKU
     * @param description the description
     * @param quantity the quantity
     * @param unitPrice the price of one, in cents
     * @param discount the discount in percent, or {@code null}
     */
    public record LineItem(
            String sku, String description, int quantity, long unitPrice, Integer discount) {}

    /**
     * A card.
     *
     * @param network the network
     * @param last4 the last 4 digits
     */
    public record Card(String network, int last4) {}

    /**
     * Creates the dataset.
     *
     * @param count the number of line items
     * @return the dataset
     */
    public static OrderData create(int count) {
        Rng rng = new Rng(0x2545_F491_4F6C_DD1DL);
        List<LineItem> items = new ArrayList<>(count);
        for (int index = 0; index < count; index++) {
            items.add(lineItem(rng, index));
        }
        Map<String, String> attributes =
                Map.of(
                        "campaign", "autumn-sale-2026",
                        "channel", "web",
                        "currency", "USD",
                        "gift", "false",
                        "locale", "en-US",
                        "priority", "standard",
                        "source", "newsletter",
                        "warehouse", "east-3");
        Address address = new Address("1234 Elm Street, Apt 56", "Springfield", "62704", "US");
        return new OrderData(
                9_000_000_123_456L,
                new Customer(77_123_456, "Alice Johnson", "alice.johnson@example.com", address),
                items,
                new TreeMap<>(attributes),
                2,
                new Card("visa", 4242),
                1_763_424_000_123L,
                "Leave at the front desk if nobody answers.");
    }

    @Override
    public long checksum() {
        long h = Checksum.mix(Checksum.SEED, this.id);
        h = Checksum.mix(h, this.customer.id());
        h = Checksum.mixText(h, this.customer.name());
        h = Checksum.mixText(h, this.customer.email());
        Address address = this.customer.address();
        h = Checksum.mixText(h, address.street());
        h = Checksum.mixText(h, address.city());
        h = Checksum.mixText(h, address.zip());
        h = Checksum.mixText(h, address.country());
        h = Checksum.mix(h, this.items.size());
        for (LineItem item : this.items) {
            h = Checksum.mixText(h, item.sku());
            h = Checksum.mixText(h, item.description());
            h = Checksum.mix(h, item.quantity());
            h = Checksum.mix(h, item.unitPrice());
            h = Checksum.mixOption(h, Optional.ofNullable(item.discount()));
        }
        h = Checksum.mix(h, this.attributes.size());
        for (Map.Entry<String, String> attribute : this.attributes.entrySet()) {
            h = Checksum.mixText(h, attribute.getKey());
            h = Checksum.mixText(h, attribute.getValue());
        }
        h = Checksum.mix(h, this.status);
        h = Checksum.mix(Checksum.mixText(h, this.payment.network()), this.payment.last4());
        h = Checksum.mix(h, this.created);
        return Checksum.mixText(h, this.notes);
    }

    @Override
    public long readOne() {
        LineItem item = this.items.get(Checksum.readIndex(this.items.size()));
        return Checksum.mix(item.quantity(), this.attributes.get(READ_KEY).length());
    }

    /**
     * Creates the line item at the index.
     *
     * @param rng the generator
     * @param index the index
     * @return the line item
     */
    private static LineItem lineItem(Rng rng, int index) {
        StringBuilder description = new StringBuilder();
        int words = 3 + rng.below(4);
        for (int word = 0; word < words; word++) {
            description.append(word > 0 ? " " : "").append(rng.pick(WORDS));
        }
        String sku = String.format(Locale.ROOT, "SKU-%06d", rng.below(1_000_000));
        int quantity = 1 + rng.below(9);
        long unitPrice = 199 + rng.below(50_000);
        Integer discount = index % 3 == 0 ? 5 + rng.below(20) : null;
        return new LineItem(sku, description.toString(), quantity, unitPrice, discount);
    }
}
