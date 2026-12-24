package cases

import (
	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/bench-go/model"
	"github.com/proto-packet/proto-packet/test/bench-go/schema/pp_message/wide"
)

// highTagsMessage creates the case of the wide dataset as a message with tags above 64.
func highTagsMessage(data model.Wide) Case {
	native := func(data model.Wide) wide.HighTags {
		return wide.HighTags{
			F01: data.Fields[0],
			F02: data.Fields[1],
			F03: data.Fields[2],
			F04: data.Fields[3],
			F05: data.Fields[4],
			F06: data.Fields[5],
			F07: data.Fields[6],
			F08: data.Fields[7],
			F09: data.Fields[8],
			F10: data.Fields[9],
			F11: data.Fields[10],
			F12: data.Fields[11],
			F13: data.Fields[12],
			F14: data.Fields[13],
			F15: data.Fields[14],
			F16: data.Fields[15],
			F17: data.Fields[16],
			F18: data.Fields[17],
			F19: data.Fields[18],
			F20: data.Fields[19],
			F21: data.Fields[20],
			F22: data.Fields[21],
			F23: data.Fields[22],
			F24: data.Fields[23],
			F25: data.Fields[24],
			F26: data.Fields[25],
			F27: data.Fields[26],
			F28: data.Fields[27],
			F29: data.Fields[28],
			F30: data.Fields[29],
			F31: data.Fields[30],
			F32: data.Fields[31],
		}
	}
	return newCase(data, flavour[model.Wide, wide.HighTags, wide.HighTagsRef]{
		name:   "message",
		native: native,
		// a type with no collections to map is its own builder
		builder: func(data model.Wide) protopacket.Encodable {
			value := native(data)
			return &value
		},
		ref: wide.NewHighTagsRef,
		sum: func(r wide.HighTagsRef) uint64 {
			return model.MixOptions([32]protopacket.Option[uint32]{
				r.F01(),
				r.F02(),
				r.F03(),
				r.F04(),
				r.F05(),
				r.F06(),
				r.F07(),
				r.F08(),
				r.F09(),
				r.F10(),
				r.F11(),
				r.F12(),
				r.F13(),
				r.F14(),
				r.F15(),
				r.F16(),
				r.F17(),
				r.F18(),
				r.F19(),
				r.F20(),
				r.F21(),
				r.F22(),
				r.F23(),
				r.F24(),
				r.F25(),
				r.F26(),
				r.F27(),
				r.F28(),
				r.F29(),
				r.F30(),
				r.F31(),
				r.F32(),
			})
		},
		one: func(r wide.HighTagsRef) uint64 {
			return uint64(r.F20().Value)
		},
	})
}
