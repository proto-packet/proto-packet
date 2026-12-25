package cases

import (
	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/bench-go/model"
	"github.com/proto-packet/proto-packet/test/bench-go/schema/pp_struct/small"
)

// smallStruct creates the case of the small dataset as a struct.
func smallStruct(data model.Small) Case {
	native := func(data model.Small) small.Small {
		return small.Small{
			Id:      data.ID,
			UserId:  data.UserID,
			Created: protopacket.Millitime(data.Created),
			Name:    data.Name,
			Email:   data.Email,
			Role:    small.Role(data.Role),
			Active:  data.Active,
			Age:     data.Age,
		}
	}
	return newCase(data, flavour[model.Small, small.Small, small.SmallRef]{
		name:   "struct",
		native: native,
		// a type with no collections to map is its own builder
		builder: func(data model.Small) protopacket.Encodable {
			value := native(data)
			return &value
		},
		ref: small.NewSmallRef,
		sum: func(r small.SmallRef) uint64 {
			h := model.Mix(model.Seed, r.Id())
			h = model.Mix(h, uint64(r.UserId()))
			h = model.Mix(h, uint64(r.Created()))
			h = model.MixText(h, r.Name())
			h = model.MixText(h, r.Email())
			h = model.Mix(h, uint64(r.Role()))
			h = model.MixBool(h, r.Active())
			return model.MixOption(h, r.Age())
		},
		one: func(r small.SmallRef) uint64 {
			return uint64(len(r.Email()))
		},
	})
}
