package io.github.protopacket.bench.cases;

import io.github.protopacket.Mapped;
import io.github.protopacket.Source;
import io.github.protopacket.bench.model.Checksum;
import io.github.protopacket.bench.model.OrderData;
import io.github.protopacket.bench.pp_message.order.Address;
import io.github.protopacket.bench.pp_message.order.AddressBuilder;
import io.github.protopacket.bench.pp_message.order.AddressRef;
import io.github.protopacket.bench.pp_message.order.Card;
import io.github.protopacket.bench.pp_message.order.CardBuilder;
import io.github.protopacket.bench.pp_message.order.CardRef;
import io.github.protopacket.bench.pp_message.order.Customer;
import io.github.protopacket.bench.pp_message.order.CustomerBuilder;
import io.github.protopacket.bench.pp_message.order.CustomerRef;
import io.github.protopacket.bench.pp_message.order.LineItem;
import io.github.protopacket.bench.pp_message.order.LineItemBuilder;
import io.github.protopacket.bench.pp_message.order.LineItemRef;
import io.github.protopacket.bench.pp_message.order.Order;
import io.github.protopacket.bench.pp_message.order.OrderBuilder;
import io.github.protopacket.bench.pp_message.order.OrderRef;
import io.github.protopacket.bench.pp_message.order.Payment;
import io.github.protopacket.bench.pp_message.order.PaymentBuilder;
import io.github.protopacket.bench.pp_message.order.Status;
import io.github.protopacket.types.Millitime;

import java.util.List;
import java.util.Map;

/** The {@code order} dataset, as messages. */
final class OrderMessage extends Case<OrderData, Order, OrderRef> {

    /**
     * Creates the case.
     *
     * @param data the data
     */
    OrderMessage(OrderData data) {
        super(data, create(data), Order.CODEC, OrderRef.VIEWER);
    }

    @Override
    Order toNative(OrderData data) {
        return create(data);
    }

    @Override
    Source<Order> toBuilder(OrderData data) {
        OrderData.Customer customer = data.customer();
        OrderData.Address address = customer.address();
        return new OrderBuilder()
                .withId(data.id())
                .withCustomer(
                        new CustomerBuilder()
                                .withId(customer.id())
                                .withName(customer.name())
                                .withEmail(customer.email())
                                .withAddress(
                                        new AddressBuilder()
                                                .withStreet(address.street())
                                                .withCity(address.city())
                                                .withZip(address.zip())
                                                .withCountry(address.country())))
                .withItems(Mapped.list(data.items(), OrderMessage::itemBuilder))
                .withAttributes(data.attributes())
                .withStatus(Status.fromTagNumber(data.status()))
                .withPayment(
                        PaymentBuilder.card(
                                new CardBuilder()
                                        .withNetwork(data.payment().network())
                                        .withLast4((short) data.payment().last4())))
                .withCreated(new Millitime(data.created()))
                .withNotes(data.notes());
    }

    @Override
    long sum(OrderRef order) {
        long h = Checksum.mix(Checksum.SEED, order.idOrDefault());
        CustomerRef customer = order.customer().orElseThrow();
        h = Checksum.mix(h, customer.idOrDefault());
        h = Checksum.mixText(h, customer.name().orElseThrow());
        h = Checksum.mixText(h, customer.email().orElseThrow());
        AddressRef address = customer.address().orElseThrow();
        h = Checksum.mixText(h, address.street().orElseThrow());
        h = Checksum.mixText(h, address.city().orElseThrow());
        h = Checksum.mixText(h, address.zip().orElseThrow());
        h = Checksum.mixText(h, address.country().orElseThrow());
        List<LineItemRef> items = order.items().orElseThrow();
        h = Checksum.mix(h, items.size());
        for (LineItemRef item : items) {
            h = Checksum.mixText(h, item.sku().orElseThrow());
            h = Checksum.mixText(h, item.description().orElseThrow());
            h = Checksum.mix(h, item.quantityOrDefault());
            h = Checksum.mix(h, item.unitPriceOrDefault());
            h = Checksum.mixOption(h, item.discount());
        }
        Map<String, String> attributes = order.attributes().orElseThrow();
        h = Checksum.mix(h, attributes.size());
        for (Map.Entry<String, String> attribute : attributes.entrySet()) {
            h = Checksum.mixText(h, attribute.getKey());
            h = Checksum.mixText(h, attribute.getValue());
        }
        h = Checksum.mix(h, order.status().orElseThrow().tagNumber());
        CardRef card = order.payment().orElseThrow().asCard().orElseThrow();
        h = Checksum.mix(Checksum.mixText(h, card.network().orElseThrow()), card.last4OrDefault());
        h = Checksum.mix(h, order.createdMillis());
        return Checksum.mixText(h, order.notes().orElseThrow());
    }

    @Override
    long one(OrderRef order) {
        List<LineItemRef> items = order.items().orElseThrow();
        LineItemRef item = items.get(Checksum.readIndex(items.size()));
        String priority = order.attributes().orElseThrow().get(OrderData.READ_KEY);
        return Checksum.mix(item.quantityOrDefault(), priority.length());
    }

    /**
     * Creates the value of the data.
     *
     * @param data the data
     * @return the value
     */
    private static Order create(OrderData data) {
        OrderData.Customer customer = data.customer();
        OrderData.Address address = customer.address();
        return new Order()
                .withId(data.id())
                .withCustomer(
                        new Customer()
                                .withId(customer.id())
                                .withName(customer.name())
                                .withEmail(customer.email())
                                .withAddress(
                                        new Address()
                                                .withStreet(address.street())
                                                .withCity(address.city())
                                                .withZip(address.zip())
                                                .withCountry(address.country())))
                .withItems(data.items().stream().map(OrderMessage::item).toList())
                .withAttributes(data.attributes())
                .withStatus(Status.fromTagNumber(data.status()))
                .withPayment(
                        new Payment.Card(
                                new Card()
                                        .withNetwork(data.payment().network())
                                        .withLast4((short) data.payment().last4())))
                .withCreated(new Millitime(data.created()))
                .withNotes(data.notes());
    }

    /**
     * Creates the value of a line item.
     *
     * @param item the line item
     * @return the value
     */
    private static LineItem item(OrderData.LineItem item) {
        LineItem value =
                new LineItem()
                        .withSku(item.sku())
                        .withDescription(item.description())
                        .withQuantity(item.quantity())
                        .withUnitPrice(item.unitPrice());
        if (item.discount() != null) {
            value.setDiscount(item.discount());
        }
        return value;
    }

    /**
     * Creates the builder of a line item.
     *
     * @param item the line item
     * @return the builder
     */
    private static LineItemBuilder itemBuilder(OrderData.LineItem item) {
        LineItemBuilder builder =
                new LineItemBuilder()
                        .withSku(item.sku())
                        .withDescription(item.description())
                        .withQuantity(item.quantity())
                        .withUnitPrice(item.unitPrice());
        if (item.discount() != null) {
            builder.setDiscount(item.discount());
        }
        return builder;
    }
}
