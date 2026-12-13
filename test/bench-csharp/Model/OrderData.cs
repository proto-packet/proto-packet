using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;
using static ProtoPacket.Bench.Model.Checksum;

namespace ProtoPacket.Bench.Model;

/// <summary>
/// An address.
/// </summary>
internal sealed record AddressData(string Street, string City, string Zip, string Country);

/// <summary>
/// A customer.
/// </summary>
internal sealed record CustomerData(ulong Id, string Name, string Email, AddressData Address);

/// <summary>
/// A line item of an order.
/// </summary>
internal sealed record LineItemData(string Sku, string Description, uint Quantity, long UnitPrice, uint? Discount);

/// <summary>
/// The status of an order.
/// </summary>
internal enum StatusData
{
    Pending = 1,
    Paid = 2,
    Shipped = 3,
    Cancelled = 4,
}

/// <summary>
/// How an order is paid: by card, to a bank account, or in cash.
/// </summary>
internal abstract record PaymentData
{
    /// <summary>
    /// A card, by its network and its last 4 digits.
    /// </summary>
    public sealed record Card(string Network, ushort Last4) : PaymentData;

    /// <summary>
    /// A bank account, by its IBAN.
    /// </summary>
    public sealed record Bank(string Iban) : PaymentData;

    /// <summary>
    /// Cash, by its amount.
    /// </summary>
    public sealed record Cash(long Amount) : PaymentData;
}

/// <summary>
/// An order, which is a document with nested records, a list, a map, an enum and a variant.
/// </summary>
internal sealed record OrderData(
    ulong Id,
    CustomerData Customer,
    List<LineItemData> Items,
    SortedDictionary<string, string> Attributes,
    StatusData Status,
    PaymentData Payment,
    long Created,
    string? Notes) : IDataset
{
    /// <summary>
    /// The key of the attribute that the <c>read one</c> measurement reads.
    /// </summary>
    public const string ReadKey = "priority";

    private static readonly string[] Words =
    [
        "organic", "cotton", "shirt", "large", "blue", "stainless", "steel", "bottle", "wireless", "charger",
        "notebook", "ruled",
    ];

    /// <inheritdoc/>
    public string Title => Items.Count == 1
        ? "order, 1 item"
        : string.Create(CultureInfo.InvariantCulture, $"order, {Items.Count:N0} items");

    /// <summary>
    /// Creates the dataset of <paramref name="count"/> line items.
    /// </summary>
    public static OrderData Create(int count)
    {
        Rng rng = new Rng(0x2545_F491_4F6C_DD1D);
        List<LineItemData> items = new List<LineItemData>(count);
        for (int index = 0; index < count; index++)
        {
            items.Add(LineItem(rng, index));
        }
        SortedDictionary<string, string> attributes = new SortedDictionary<string, string>(StringComparer.Ordinal)
        {
            ["campaign"] = "autumn-sale-2026",
            ["channel"] = "web",
            ["currency"] = "USD",
            ["gift"] = "false",
            ["locale"] = "en-US",
            ["priority"] = "standard",
            ["source"] = "newsletter",
            ["warehouse"] = "east-3",
        };
        AddressData address = new AddressData("1234 Elm Street, Apt 56", "Springfield", "62704", "US");
        CustomerData customer = new CustomerData(77_123_456, "Alice Johnson", "alice.johnson@example.com", address);
        PaymentData payment = new PaymentData.Card("visa", 4242);
        const string notes = "Leave at the front desk if nobody answers.";
        return new OrderData(
            9_000_000_123_456, customer, items, attributes, StatusData.Paid, payment, 1_763_424_000_123, notes);
    }

    /// <inheritdoc/>
    public ulong Checksum()
    {
        ulong h = Mix(Seed, Id);
        h = Mix(h, Customer.Id);
        h = MixText(h, Customer.Name);
        h = MixText(h, Customer.Email);
        h = MixText(h, Customer.Address.Street);
        h = MixText(h, Customer.Address.City);
        h = MixText(h, Customer.Address.Zip);
        h = MixText(h, Customer.Address.Country);
        h = Mix(h, (ulong)Items.Count);
        foreach (LineItemData item in Items)
        {
            h = MixText(h, item.Sku);
            h = MixText(h, item.Description);
            h = Mix(h, item.Quantity);
            h = Mix(h, (ulong)item.UnitPrice);
            h = MixOption(h, item.Discount);
        }
        h = Mix(h, (ulong)Attributes.Count);
        foreach (KeyValuePair<string, string> attribute in Attributes)
        {
            h = MixText(h, attribute.Key);
            h = MixText(h, attribute.Value);
        }
        h = Mix(h, (ulong)Status);
        h = Payment switch
        {
            PaymentData.Card card => Mix(MixText(Mix(h, 1), card.Network), card.Last4),
            PaymentData.Bank bank => MixText(Mix(h, 2), bank.Iban),
            PaymentData.Cash cash => Mix(Mix(h, 3), (ulong)cash.Amount),
            _ => throw new InvalidOperationException("a payment of no case"),
        };
        h = Mix(h, (ulong)Created);
        return Notes is null ? Mix(h, 0) : MixText(Mix(h, 1), Notes);
    }

    /// <inheritdoc/>
    public ulong ReadOne()
    {
        return Mix(Items[ReadIndex(Items.Count)].Quantity, (ulong)Attributes[ReadKey].Length);
    }

    /// <summary>
    /// Creates the line item at the <paramref name="index"/>, from the next numbers of the <paramref name="rng"/>.
    /// </summary>
    private static LineItemData LineItem(Rng rng, int index)
    {
        StringBuilder description = new StringBuilder();
        ulong words = 3 + rng.Below(4);
        for (ulong word = 0; word < words; word++)
        {
            if (word > 0)
            {
                description.Append(' ');
            }
            description.Append(rng.Pick(Words));
        }
        string sku = string.Create(CultureInfo.InvariantCulture, $"SKU-{rng.Below(1_000_000):D6}");
        uint quantity = 1 + (uint)rng.Below(9);
        long unitPrice = 199 + (long)rng.Below(50_000);
        uint? discount = index % 3 == 0 ? 5 + (uint)rng.Below(20) : null;
        return new LineItemData(sku, description.ToString(), quantity, unitPrice, discount);
    }
}
