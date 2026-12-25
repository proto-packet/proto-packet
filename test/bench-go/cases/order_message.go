package cases

import (
	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/bench-go/model"
	"github.com/proto-packet/proto-packet/test/bench-go/schema/pp_message/order"
)

// orderMessage creates the case of the order dataset as messages.
func orderMessage(data model.Order) Case {
	customer := func(c model.Customer) order.Customer {
		return order.Customer{
			Id:    protopacket.Some(c.ID),
			Name:  protopacket.Some(c.Name),
			Email: protopacket.Some(c.Email),
			Address: protopacket.Some(order.Address{
				Street:  protopacket.Some(c.Address.Street),
				City:    protopacket.Some(c.Address.City),
				Zip:     protopacket.Some(c.Address.Zip),
				Country: protopacket.Some(c.Address.Country),
			}),
		}
	}
	item := func(item model.LineItem) order.LineItem {
		return order.LineItem{
			Sku:         protopacket.Some(item.SKU),
			Description: protopacket.Some(item.Description),
			Quantity:    protopacket.Some(item.Quantity),
			UnitPrice:   protopacket.Some(item.UnitPrice),
			Discount:    item.Discount,
		}
	}
	payment := func(c model.Card) order.Payment {
		return &order.PaymentCard{Value: order.Card{
			Network: protopacket.Some(c.Network),
			Last4:   protopacket.Some(c.Last4),
		}}
	}
	return newCase(data, flavour[model.Order, order.Order, order.OrderRef]{
		name: "message",
		native: func(data model.Order) order.Order {
			return order.Order{
				Id:         protopacket.Some(data.ID),
				Customer:   protopacket.Some(customer(data.Customer)),
				Items:      protopacket.Some(mapSlice(data.Items, item)),
				Attributes: protopacket.Some(data.Attributes),
				Status:     protopacket.Some(order.Status(data.Status)),
				Payment:    protopacket.Some(payment(data.Payment)),
				Created:    protopacket.Some(protopacket.Millitime(data.Created)),
				Notes:      protopacket.Some(data.Notes),
			}
		},
		builder: func(data model.Order) protopacket.Encodable {
			var attributes protopacket.Entries[string, string] = protopacket.EntriesOf(data.Attributes)
			return &order.OrderBuilder{
				Id:         protopacket.Some(data.ID),
				Customer:   protopacket.Some(customer(data.Customer)),
				Items:      protopacket.Some(protopacket.MapList(data.Items, item)),
				Attributes: protopacket.Some(attributes),
				Status:     protopacket.Some(order.Status(data.Status)),
				Payment:    protopacket.Some(payment(data.Payment)),
				Created:    protopacket.Some(protopacket.Millitime(data.Created)),
				Notes:      protopacket.Some(data.Notes),
			}
		},
		ref: order.NewOrderRef,
		sum: func(r order.OrderRef) uint64 {
			h := model.Mix(model.Seed, r.Id().Value)
			customer := r.Customer().Value
			h = model.Mix(h, customer.Id().Value)
			h = model.MixText(h, customer.Name().Value)
			h = model.MixText(h, customer.Email().Value)
			address := customer.Address().Value
			h = model.MixText(h, address.Street().Value)
			h = model.MixText(h, address.City().Value)
			h = model.MixText(h, address.Zip().Value)
			h = model.MixText(h, address.Country().Value)
			items := r.Items().Value
			h = model.Mix(h, uint64(items.Len()))
			for _, item := range items.All() {
				h = model.MixText(h, item.Sku().Value)
				h = model.MixText(h, item.Description().Value)
				h = model.Mix(h, uint64(item.Quantity().Value))
				h = model.Mix(h, uint64(item.UnitPrice().Value))
				h = model.MixOption(h, item.Discount())
			}
			attributes := r.Attributes().Value
			h = model.Mix(h, uint64(attributes.Len()))
			for key, value := range attributes.All() {
				h = model.MixText(h, key)
				h = model.MixText(h, value)
			}
			h = model.Mix(h, uint64(r.Status().Value))
			card, _ := r.Payment().Value.Card()
			h = model.MixText(h, card.Network().Value)
			h = model.Mix(h, uint64(card.Last4().Value))
			h = model.Mix(h, uint64(r.Created().Value))
			return model.MixText(h, r.Notes().Value)
		},
		one: func(r order.OrderRef) uint64 {
			items := r.Items().Value
			item := items.At(model.ReadIndex(items.Len()))
			priority, _ := r.Attributes().Value.Get(model.ReadKey)
			return model.Mix(uint64(item.Quantity().Value), uint64(len(priority)))
		},
	})
}
