package model

import (
	"fmt"
	"slices"
	"strings"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
)

// Address is an address.
type Address struct {
	Street  string
	City    string
	Zip     string
	Country string
}

// Customer is a customer.
type Customer struct {
	ID      uint64
	Name    string
	Email   string
	Address Address
}

// LineItem is a line item of an order.
type LineItem struct {
	SKU         string
	Description string
	Quantity    uint32
	UnitPrice   int64
	Discount    protopacket.Option[uint32]
}

// Card is the card that an order is paid with.
type Card struct {
	Network string
	Last4   uint16
}

// Order is an order, which has nested records, a list, a map, an enum and a variant.
type Order struct {
	ID         uint64
	Customer   Customer
	Items      []LineItem
	Attributes map[string]string

	// The tag number of the status.
	Status uint16

	Payment Card
	Created int64
	Notes   string
}

// ReadKey is the key of the attribute that the ReadOne benchmark reads.
const ReadKey = "priority"

// orderWords are the words that the description of a line item picks from.
var orderWords = []string{
	"organic", "cotton", "shirt", "large", "blue", "stainless", "steel", "bottle", "wireless",
	"charger", "notebook", "ruled",
}

// NewOrder creates the dataset with the count of line items.
func NewOrder(count int) Order {
	r := &rng{state: 0x2545_F491_4F6C_DD1D}
	items := make([]LineItem, count)
	for i := range items {
		items[i] = newLineItem(r, i)
	}
	return Order{
		ID: 9_000_000_123_456,
		Customer: Customer{
			ID:    77_123_456,
			Name:  "Alice Johnson",
			Email: "alice.johnson@example.com",
			Address: Address{
				Street:  "1234 Elm Street, Apt 56",
				City:    "Springfield",
				Zip:     "62704",
				Country: "US",
			},
		},
		Items: items,
		Attributes: map[string]string{
			"campaign":  "autumn-sale-2026",
			"channel":   "web",
			"currency":  "USD",
			"gift":      "false",
			"locale":    "en-US",
			"priority":  "standard",
			"source":    "newsletter",
			"warehouse": "east-3",
		},
		Status:  2,
		Payment: Card{Network: "visa", Last4: 4242},
		Created: 1_763_424_000_123,
		Notes:   "Leave at the front desk if nobody answers.",
	}
}

// newLineItem creates the line item at the index.
func newLineItem(r *rng, index int) LineItem {
	words := make([]string, 3+r.below(4))
	for i := range words {
		words[i] = pick(r, orderWords)
	}
	sku := fmt.Sprintf("SKU-%06d", r.below(1_000_000))
	quantity := 1 + uint32(r.below(9))
	price := 199 + int64(r.below(50_000))
	var discount protopacket.Option[uint32]
	if index%3 == 0 {
		discount = protopacket.Some(5 + uint32(r.below(20)))
	}
	return LineItem{
		SKU:         sku,
		Description: strings.Join(words, " "),
		Quantity:    quantity,
		UnitPrice:   price,
		Discount:    discount,
	}
}

// Title gets the name of the dataset with its number of line items.
func (o Order) Title() string {
	return fmt.Sprintf("order-%d", len(o.Items))
}

// Checksum folds every field of the dataset into a checksum, with the attributes in order.
func (o Order) Checksum() uint64 {
	h := Mix(Seed, o.ID)
	h = Mix(h, o.Customer.ID)
	h = MixText(h, o.Customer.Name)
	h = MixText(h, o.Customer.Email)
	h = MixText(h, o.Customer.Address.Street)
	h = MixText(h, o.Customer.Address.City)
	h = MixText(h, o.Customer.Address.Zip)
	h = MixText(h, o.Customer.Address.Country)
	h = Mix(h, uint64(len(o.Items)))
	for _, item := range o.Items {
		h = MixText(h, item.SKU)
		h = MixText(h, item.Description)
		h = Mix(h, uint64(item.Quantity))
		h = Mix(h, uint64(item.UnitPrice))
		h = MixOption(h, item.Discount)
	}
	h = Mix(h, uint64(len(o.Attributes)))
	keys := make([]string, 0, len(o.Attributes))
	for key := range o.Attributes {
		keys = append(keys, key)
	}
	slices.Sort(keys)
	for _, key := range keys {
		h = MixText(h, key)
		h = MixText(h, o.Attributes[key])
	}
	h = Mix(h, uint64(o.Status))
	h = MixText(h, o.Payment.Network)
	h = Mix(h, uint64(o.Payment.Last4))
	h = Mix(h, uint64(o.Created))
	return MixText(h, o.Notes)
}

// ReadOne mixes the quantity of a late line item with the length of the attribute of ReadKey.
func (o Order) ReadOne() uint64 {
	item := o.Items[ReadIndex(len(o.Items))]
	return Mix(uint64(item.Quantity), uint64(len(o.Attributes[ReadKey])))
}
