package io.github.protopacket.bench.cases;

import io.github.protopacket.Mapped;
import io.github.protopacket.Source;
import io.github.protopacket.bench.model.Checksum;
import io.github.protopacket.bench.model.OrderData;
import io.github.protopacket.bench.pp_struct.order.Address;
import io.github.protopacket.bench.pp_struct.order.AddressBuilder;
import io.github.protopacket.bench.pp_struct.order.AddressRef;
import io.github.protopacket.bench.pp_struct.order.Card;
import io.github.protopacket.bench.pp_struct.order.CardBuilder;
import io.github.protopacket.bench.pp_struct.order.CardRef;
import io.github.protopacket.bench.pp_struct.order.Customer;
import io.github.protopacket.bench.pp_struct.order.CustomerBuilder;
import io.github.protopacket.bench.pp_struct.order.CustomerRef;
import io.github.protopacket.bench.pp_struct.order.LineItem;
import io.github.protopacket.bench.pp_struct.order.LineItemBuilder;
import io.github.protopacket.bench.pp_struct.order.LineItemRef;
import io.github.protopacket.bench.pp_struct.order.Order;
import io.github.protopacket.bench.pp_struct.order.OrderBuilder;
import io.github.protopacket.bench.pp_struct.order.OrderRef;
import io.github.protopacket.bench.pp_struct.order.Payment;
import io.github.protopacket.bench.pp_struct.order.PaymentBuilder;
import io.github.protopacket.bench.pp_struct.order.Status;
import io.github.protopacket.types.Millitime;

import java.util.List;
import java.util.Map;

/** The {@code order} dataset, as structs. */
final class OrderStruct extends Case<OrderData, Order, OrderRef> {

    /**
     * Creates the case.
     *
     * @param data the data
     */
    OrderStruct(OrderData data) {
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
        return new OrderBuilder(
                        data.id(),
                        new CustomerBuilder(
                                customer.id(),
                                customer.name(),
                                customer.email(),
                                new AddressBuilder(
                                        address.street(),
                                        address.city(),
                                        address.zip(),
                                        address.country())),
                        Mapped.list(data.items(), OrderStruct::itemBuilder),
                        data.attributes(),
                        Status.fromTagNumber(data.status()),
                        PaymentBuilder.card(
                                new CardBuilder(
                                        data.payment().network(), (short) data.payment().last4())),
                        new Millitime(data.created()))
                .withNotes(data.notes());
    }

    @Override
    long sum(OrderRef order) {
        long h = Checksum.mix(Checksum.SEED, order.id());
        CustomerRef customer = order.customer();
        h = Checksum.mix(h, customer.id());
        h = Checksum.mixText(h, customer.name());
        h = Checksum.mixText(h, customer.email());
        AddressRef address = customer.address();
        h = Checksum.mixText(h, address.street());
        h = Checksum.mixText(h, address.city());
        h = Checksum.mixText(h, address.zip());
        h = Checksum.mixText(h, address.country());
        List<LineItemRef> items = order.items();
        h = Checksum.mix(h, items.size());
        for (LineItemRef item : items) {
            h = Checksum.mixText(h, item.sku());
            h = Checksum.mixText(h, item.description());
            h = Checksum.mix(h, item.quantity());
            h = Checksum.mix(h, item.unitPrice());
            h = Checksum.mixOption(h, item.discount());
        }
        Map<String, String> attributes = order.attributes();
        h = Checksum.mix(h, attributes.size());
        for (Map.Entry<String, String> attribute : attributes.entrySet()) {
            h = Checksum.mixText(h, attribute.getKey());
            h = Checksum.mixText(h, attribute.getValue());
        }
        h = Checksum.mix(h, order.status().tagNumber());
        CardRef card = order.payment().asCard().orElseThrow();
        h = Checksum.mix(Checksum.mixText(h, card.network()), card.last4());
        h = Checksum.mix(h, order.createdMillis());
        return Checksum.mixText(h, order.notes().orElseThrow());
    }

    @Override
    long one(OrderRef order) {
        List<LineItemRef> items = order.items();
        LineItemRef item = items.get(Checksum.readIndex(items.size()));
        String priority = order.attributes().get(OrderData.READ_KEY);
        return Checksum.mix(item.quantity(), priority.length());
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
        return new Order(
                        data.id(),
                        new Customer(
                                customer.id(),
                                customer.name(),
                                customer.email(),
                                new Address(
                                        address.street(),
                                        address.city(),
                                        address.zip(),
                                        address.country())),
                        data.items().stream().map(OrderStruct::item).toList(),
                        data.attributes(),
                        Status.fromTagNumber(data.status()),
                        new Payment.Card(
                                new Card(data.payment().network(), (short) data.payment().last4())),
                        new Millitime(data.created()))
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
                new LineItem(item.sku(), item.description(), item.quantity(), item.unitPrice());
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
                new LineItemBuilder(
                        item.sku(), item.description(), item.quantity(), item.unitPrice());
        if (item.discount() != null) {
            builder.setDiscount(item.discount());
        }
        return builder;
    }
}
