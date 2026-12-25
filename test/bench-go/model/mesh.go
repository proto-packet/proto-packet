package model

import (
	"fmt"
	"math"
)

// Vec3 is a point.
type Vec3 struct {
	X, Y, Z float32
}

// Triangle is a triangle of 3 points and its normal.
type Triangle struct {
	V0, V1, V2, Normal Vec3
}

// Mesh is a list of triangles, which are fixed-size records of numbers.
type Mesh struct {
	Triangles []Triangle
}

// NewMesh creates the dataset with the count of triangles.
func NewMesh(count int) Mesh {
	r := &rng{state: 0xD1B5_4A32_D192_ED03}
	point := func() Vec3 {
		x, y, z := r.float(), r.float(), r.float()
		return Vec3{X: x, Y: y, Z: z}
	}
	triangles := make([]Triangle, count)
	for i := range triangles {
		v0, v1, v2, normal := point(), point(), point(), point()
		triangles[i] = Triangle{V0: v0, V1: v1, V2: v2, Normal: normal}
	}
	return Mesh{Triangles: triangles}
}

// Title gets the name of the dataset with its number of triangles.
func (m Mesh) Title() string {
	return fmt.Sprintf("mesh-%d", len(m.Triangles))
}

// Checksum folds every field of the dataset into a checksum.
func (m Mesh) Checksum() uint64 {
	h := Mix(Seed, uint64(len(m.Triangles)))
	for _, t := range m.Triangles {
		h = MixPoint(h, t.V0.X, t.V0.Y, t.V0.Z)
		h = MixPoint(h, t.V1.X, t.V1.Y, t.V1.Z)
		h = MixPoint(h, t.V2.X, t.V2.Y, t.V2.Z)
		h = MixPoint(h, t.Normal.X, t.Normal.Y, t.Normal.Z)
	}
	return h
}

// ReadOne gets the bits of the last coordinate of a late triangle.
func (m Mesh) ReadOne() uint64 {
	return uint64(math.Float32bits(m.Triangles[ReadIndex(len(m.Triangles))].Normal.Z))
}
