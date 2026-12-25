package cases

import (
	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/bench-go/model"
	"github.com/proto-packet/proto-packet/test/bench-go/schema/pp_message/small"
)

// smallMessage creates the case of the small dataset as a message.
func smallMessage(data model.Small) Case {
	native := func(data model.Small) small.Small {
		return small.Small{
			Id:      protopacket.Some(data.ID),
			UserId:  protopacket.Some(data.UserID),
			Created: protopacket.Some(protopacket.Millitime(data.Created)),
			Name:    protopacket.Some(data.Name),
			Email:   protopacket.Some(data.Email),
			Role:    protopacket.Some(small.Role(data.Role)),
			Active:  protopacket.Some(data.Active),
			Age:     data.Age,
		}
	}
	return newCase(data, flavour[model.Small, small.Small, small.SmallRef]{
		name:   "message",
		native: native,
		// a type with no collections to map is its own builder
		builder: func(data model.Small) protopacket.Encodable {
			value := native(data)
			return &value
		},
		ref: small.NewSmallRef,
		sum: func(r small.SmallRef) uint64 {
			h := model.Mix(model.Seed, r.Id().Value)
			h = model.Mix(h, uint64(r.UserId().Value))
			h = model.Mix(h, uint64(r.Created().Value))
			h = model.MixText(h, r.Name().Value)
			h = model.MixText(h, r.Email().Value)
			h = model.Mix(h, uint64(r.Role().Value))
			h = model.MixBool(h, r.Active().Value)
			return model.MixOption(h, r.Age())
		},
		one: func(r small.SmallRef) uint64 {
			return uint64(len(r.Email().Value))
		},
	})
}
