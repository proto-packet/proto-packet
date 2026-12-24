package cases

import (
	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/bench-go/model"
	"github.com/proto-packet/proto-packet/test/bench-go/schema/pp_struct/order"
)

// orderStruct creates the case of the order dataset as structs.
func orderStruct(data model.Order) Case {
	customer := func(c model.Customer) order.Customer {
		return order.Customer{
			Id:      c.ID,
			Name:    c.Name,
			Email:   c.Email,
			Address: order.Address(c.Address),
		}
	}
	item := func(item model.LineItem) order.LineItem {
		return order.LineItem{
			Sku:         item.SKU,
			Description: item.Description,
			Quantity:    item.Quantity,
			UnitPrice:   item.UnitPrice,
			Discount:    item.Discount,
		}
	}
	payment := func(c model.Card) order.Payment {
		return &order.PaymentCard{Value: order.Card(c)}
	}
	return newCase(data, flavour[model.Order, order.Order, order.OrderRef]{
		name: "struct",
		native: func(data model.Order) order.Order {
			return order.Order{
				Id:         data.ID,
				Customer:   customer(data.Customer),
				Items:      mapSlice(data.Items, item),
				Attributes: data.Attributes,
				Status:     order.Status(data.Status),
				Payment:    payment(data.Payment),
				Created:    protopacket.Millitime(data.Created),
				Notes:      protopacket.Some(data.Notes),
			}
		},
		builder: func(data model.Order) protopacket.Encodable {
			return &order.OrderBuilder{
				Id:         data.ID,
				Customer:   customer(data.Customer),
				Items:      protopacket.MapList(data.Items, item),
				Attributes: protopacket.EntriesOf(data.Attributes),
				Status:     order.Status(data.Status),
				Payment:    payment(data.Payment),
				Created:    protopacket.Millitime(data.Created),
				Notes:      protopacket.Some(data.Notes),
			}
		},
		ref: order.NewOrderRef,
		sum: func(r order.OrderRef) uint64 {
			h := model.Mix(model.Seed, r.Id())
			customer := r.Customer()
			h = model.Mix(h, customer.Id())
			h = model.MixText(h, customer.Name())
			h = model.MixText(h, customer.Email())
			address := customer.Address()
			h = model.MixText(h, address.Street())
			h = model.MixText(h, address.City())
			h = model.MixText(h, address.Zip())
			h = model.MixText(h, address.Country())
			items := r.Items()
			h = model.Mix(h, uint64(items.Len()))
			for _, item := range items.All() {
				h = model.MixText(h, item.Sku())
				h = model.MixText(h, item.Description())
				h = model.Mix(h, uint64(item.Quantity()))
				h = model.Mix(h, uint64(item.UnitPrice()))
				h = model.MixOption(h, item.Discount())
			}
			attributes := r.Attributes()
			h = model.Mix(h, uint64(attributes.Len()))
			for key, value := range attributes.All() {
				h = model.MixText(h, key)
				h = model.MixText(h, value)
			}
			h = model.Mix(h, uint64(r.Status()))
			card, _ := r.Payment().Card()
			h = model.MixText(h, card.Network())
			h = model.Mix(h, uint64(card.Last4()))
			h = model.Mix(h, uint64(r.Created()))
			return model.MixText(h, r.Notes().Value)
		},
		one: func(r order.OrderRef) uint64 {
			items := r.Items()
			item := items.At(model.ReadIndex(items.Len()))
			priority, _ := r.Attributes().Get(model.ReadKey)
			return model.Mix(uint64(item.Quantity()), uint64(len(priority)))
		},
	})
}
