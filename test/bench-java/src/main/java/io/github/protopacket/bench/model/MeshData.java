package io.github.protopacket.bench.model;

import java.util.ArrayList;
import java.util.List;

/**
 * A mesh, which is a list of fixed-size records of floats.
 *
 * @param triangles the triangles of the mesh
 */
public record MeshData(List<Triangle> triangles) implements Dataset {

    /**
     * A point.
     *
     * @param x the x
     * @param y the y
     * @param z the z
     */
    public record Point(float x, float y, float z) {}

    /**
     * A triangle.
     *
     * @param v0 the first point
     * @param v1 the second point
     * @param v2 the third point
     * @param normal the normal
     */
    public record Triangle(Point v0, Point v1, Point v2, Point normal) {}

    /**
     * Creates the dataset.
     *
     * @param count the number of triangles
     * @return the dataset
     */
    public static MeshData create(int count) {
        Rng rng = new Rng(0xD1B5_4A32_D192_ED03L);
        List<Triangle> triangles = new ArrayList<>(count);
        for (int index = 0; index < count; index++) {
            triangles.add(new Triangle(point(rng), point(rng), point(rng), point(rng)));
        }
        return new MeshData(triangles);
    }

    @Override
    public long checksum() {
        long h = Checksum.mix(Checksum.SEED, this.triangles.size());
        for (Triangle triangle : this.triangles) {
            h = mix(h, triangle.v0());
            h = mix(h, triangle.v1());
            h = mix(h, triangle.v2());
            h = mix(h, triangle.normal());
        }
        return h;
    }

    @Override
    public long readOne() {
        int index = Checksum.readIndex(this.triangles.size());
        return Checksum.bits(this.triangles.get(index).normal().z());
    }

    /**
     * Folds a point into a checksum.
     *
     * @param h the checksum
     * @param point the point
     * @return the new checksum
     */
    private static long mix(long h, Point point) {
        return Checksum.mixPoint(h, point.x(), point.y(), point.z());
    }

    /**
     * Creates a point.
     *
     * @param rng the generator
     * @return the point
     */
    private static Point point(Rng rng) {
        return new Point(rng.nextFloat(), rng.nextFloat(), rng.nextFloat());
    }
}
