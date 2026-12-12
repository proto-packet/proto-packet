using System;
using System.Buffers;
using System.Collections.Generic;
using System.Linq;
using ProtoPacket.Bench.Model;
using ProtoPacket.Bench.PpMessage.Order_;
using ProtoPacket.Codecs;
using static ProtoPacket.Bench.Model.Checksum;

namespace ProtoPacket.Bench.Cases.Message;

/// <summary>
/// The order dataset, as messages.
/// </summary>
internal sealed class OrderMessage(OrderData data) : Case<OrderData, Order, OrderRef, OrderCodec>(data, "message", Native(data))
{
    /// <inheritdoc/>
    protected override Order ToNative(OrderData data)
    {
        return Native(data);
    }

    /// <inheritdoc/>
    protected override void WriteBuilder(OrderData data, IBufferWriter<byte> buffer)
    {
        AddressData address = data.Customer.Address;
        new OrderBuilder
        {
            Id = data.Id,
            Customer = new CustomerBuilder
            {
                Id = data.Customer.Id,
                Name = data.Customer.Name,
                Email = data.Customer.Email,
                Address = new AddressBuilder
                {
                    Street = address.Street,
                    City = address.City,
                    Zip = address.Zip,
                    Country = address.Country,
                },
            },
            Items = BuildList<LineItemBuilder, LineItemBuilder>.Map(data.Items, static item => new LineItemBuilder
            {
                Sku = item.Sku,
                Description = item.Description,
                Quantity = item.Quantity,
                UnitPrice = item.UnitPrice,
                Discount = item.Discount,
            }),
            Attributes = BuildMap<string, StringCodec, string, StringCodec>.Of(data.Attributes),
            Status = (Status)data.Status,
            Payment = data.Payment switch
            {
                PaymentData.Card card => new PaymentBuilder.Card(new CardBuilder { Network = card.Network, Last4 = card.Last4 }),
                PaymentData.Bank bank => new PaymentBuilder.Bank(bank.Iban),
                PaymentData.Cash cash => new PaymentBuilder.Cash(cash.Amount),
                _ => throw new InvalidOperationException("a payment of no case"),
            },
            Created = new Millitime(data.Created),
            Notes = data.Notes,
        }.Encode(buffer);
    }

    /// <inheritdoc/>
    protected override ulong Sum(OrderRef order)
    {
        ulong h = Mix(Seed, order.Id ?? 0);
        CustomerRef customer = order.Customer!.Value;
        h = Mix(h, customer.Id ?? 0);
        h = MixText(h, customer.Name);
        h = MixText(h, customer.Email);
        AddressRef address = customer.Address!.Value;
        h = MixText(h, address.Street);
        h = MixText(h, address.City);
        h = MixText(h, address.Zip);
        h = MixText(h, address.Country);
        ListRef<LineItem, LineItemRef, LineItemCodec> items = order.Items!.Value;
        h = Mix(h, (ulong)items.Count);
        foreach (LineItemRef item in items)
        {
            h = MixText(h, item.Sku);
            h = MixText(h, item.Description);
            h = Mix(h, item.Quantity ?? 0);
            h = Mix(h, (ulong)(item.UnitPrice ?? 0));
            h = MixOption(h, item.Discount);
        }
        MapRef<string, string, StringCodec, string, string, StringCodec> attributes = order.Attributes!.Value;
        h = Mix(h, (ulong)attributes.Count);
        foreach (KeyValuePair<string, string> attribute in attributes)
        {
            h = MixText(h, attribute.Key);
            h = MixText(h, attribute.Value);
        }
        h = Mix(h, (ulong)(order.Status ?? 0));
        h = SumPayment(h, order.Payment!.Value);
        h = Mix(h, (ulong)(order.Created?.Milliseconds ?? 0));
        return order.Notes is { } notes ? MixText(Mix(h, 1), notes) : Mix(h, 0);
    }

    /// <inheritdoc/>
    protected override ulong One(OrderRef order)
    {
        ListRef<LineItem, LineItemRef, LineItemCodec> items = order.Items!.Value;
        uint quantity = items[ReadIndex(items.Count)].Quantity ?? 0;
        order.Attributes!.Value.TryGetValue(OrderData.ReadKey, out string? priority);
        return Mix(quantity, (ulong)(priority?.Length ?? 0));
    }

    private static ulong SumPayment(ulong h, PaymentRef payment)
    {
        if (payment.TryGetCard(out CardRef card))
        {
            return Mix(MixText(Mix(h, 1), card.Network), card.Last4 ?? 0);
        }
        if (payment.TryGetBank(out string? iban))
        {
            return MixText(Mix(h, 2), iban);
        }
        return payment.TryGetCash(out long amount) ? Mix(Mix(h, 3), (ulong)amount) : h;
    }

    private static Order Native(OrderData data)
    {
        AddressData address = data.Customer.Address;
        return new Order
        {
            Id = data.Id,
            Customer = new Customer
            {
                Id = data.Customer.Id,
                Name = data.Customer.Name,
                Email = data.Customer.Email,
                Address = new Address
                {
                    Street = address.Street,
                    City = address.City,
                    Zip = address.Zip,
                    Country = address.Country,
                },
            },
            Items =
            [
                .. data.Items.Select(static item => new LineItem
                {
                    Sku = item.Sku,
                    Description = item.Description,
                    Quantity = item.Quantity,
                    UnitPrice = item.UnitPrice,
                    Discount = item.Discount,
                }),
            ],
            Attributes = new SortedDictionary<string, string>(data.Attributes, StringComparer.Ordinal),
            Status = (Status)data.Status,
            Payment = data.Payment switch
            {
                PaymentData.Card card => new Payment.Card(new Card { Network = card.Network, Last4 = card.Last4 }),
                PaymentData.Bank bank => new Payment.Bank(bank.Iban),
                PaymentData.Cash cash => new Payment.Cash(cash.Amount),
                _ => throw new InvalidOperationException("a payment of no case"),
            },
            Created = new Millitime(data.Created),
            Notes = data.Notes,
        };
    }
}
