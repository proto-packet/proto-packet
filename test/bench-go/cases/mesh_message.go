package cases

import (
	"math"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/bench-go/model"
	"github.com/proto-packet/proto-packet/test/bench-go/schema/pp_message/mesh"
)

// meshMessage creates the case of the mesh dataset as a message of structs.
func meshMessage(data model.Mesh) Case {
	triangle := func(t model.Triangle) mesh.Triangle {
		return mesh.Triangle{
			V0:     mesh.Vec3(t.V0),
			V1:     mesh.Vec3(t.V1),
			V2:     mesh.Vec3(t.V2),
			Normal: mesh.Vec3(t.Normal),
		}
	}
	mix := func(h uint64, r mesh.Vec3Ref) uint64 {
		return model.MixPoint(h, r.X(), r.Y(), r.Z())
	}
	return newCase(data, flavour[model.Mesh, mesh.Mesh, mesh.MeshRef]{
		name: "message",
		native: func(data model.Mesh) mesh.Mesh {
			return mesh.Mesh{Triangles: protopacket.Some(mapSlice(data.Triangles, triangle))}
		},
		builder: func(data model.Mesh) protopacket.Encodable {
			return &mesh.MeshBuilder{Triangles: protopacket.Some(protopacket.MapList(data.Triangles, triangle))}
		},
		ref: mesh.NewMeshRef,
		sum: func(r mesh.MeshRef) uint64 {
			triangles := r.Triangles().Value
			h := model.Mix(model.Seed, uint64(triangles.Len()))
			for _, triangle := range triangles.All() {
				h = mix(h, triangle.V0())
				h = mix(h, triangle.V1())
				h = mix(h, triangle.V2())
				h = mix(h, triangle.Normal())
			}
			return h
		},
		one: func(r mesh.MeshRef) uint64 {
			triangles := r.Triangles().Value
			triangle := triangles.At(model.ReadIndex(triangles.Len()))
			return uint64(math.Float32bits(triangle.Normal().Z()))
		},
	})
}
