package io.github.protopacket.bench.cases;

import io.github.protopacket.Mapped;
import io.github.protopacket.Source;
import io.github.protopacket.bench.model.Checksum;
import io.github.protopacket.bench.model.MeshData;
import io.github.protopacket.bench.pp_message.mesh.Mesh;
import io.github.protopacket.bench.pp_message.mesh.MeshBuilder;
import io.github.protopacket.bench.pp_message.mesh.MeshRef;
import io.github.protopacket.bench.pp_message.mesh.Triangle;
import io.github.protopacket.bench.pp_message.mesh.TriangleBuilder;
import io.github.protopacket.bench.pp_message.mesh.TriangleRef;
import io.github.protopacket.bench.pp_message.mesh.Vec3;
import io.github.protopacket.bench.pp_message.mesh.Vec3Builder;
import io.github.protopacket.bench.pp_message.mesh.Vec3Ref;

import java.util.List;

/** The {@code mesh} dataset, as a message of structs. */
final class MeshMessage extends Case<MeshData, Mesh, MeshRef> {

    /**
     * Creates the case.
     *
     * @param data the data
     */
    MeshMessage(MeshData data) {
        super(data, create(data), Mesh.CODEC, MeshRef.VIEWER);
    }

    @Override
    Mesh toNative(MeshData data) {
        return create(data);
    }

    @Override
    Source<Mesh> toBuilder(MeshData data) {
        return new MeshBuilder()
                .withTriangles(Mapped.list(data.triangles(), MeshMessage::triangleBuilder));
    }

    @Override
    long sum(MeshRef mesh) {
        List<TriangleRef> triangles = mesh.triangles().orElseThrow();
        long h = Checksum.mix(Checksum.SEED, triangles.size());
        for (TriangleRef triangle : triangles) {
            h = mix(h, triangle.v0());
            h = mix(h, triangle.v1());
            h = mix(h, triangle.v2());
            h = mix(h, triangle.normal());
        }
        return h;
    }

    @Override
    long one(MeshRef mesh) {
        List<TriangleRef> triangles = mesh.triangles().orElseThrow();
        int index = Checksum.readIndex(triangles.size());
        return Checksum.bits(triangles.get(index).normal().z());
    }

    /**
     * Folds a point into a checksum.
     *
     * @param h the checksum
     * @param point the point
     * @return the new checksum
     */
    private static long mix(long h, Vec3Ref point) {
        return Checksum.mixPoint(h, point.x(), point.y(), point.z());
    }

    /**
     * Creates the value of the data.
     *
     * @param data the data
     * @return the value
     */
    private static Mesh create(MeshData data) {
        return new Mesh()
                .withTriangles(data.triangles().stream().map(MeshMessage::triangle).toList());
    }

    /**
     * Creates the value of a triangle.
     *
     * @param triangle the triangle
     * @return the value
     */
    private static Triangle triangle(MeshData.Triangle triangle) {
        return new Triangle(
                point(triangle.v0()),
                point(triangle.v1()),
                point(triangle.v2()),
                point(triangle.normal()));
    }

    /**
     * Creates the value of a point.
     *
     * @param point the point
     * @return the value
     */
    private static Vec3 point(MeshData.Point point) {
        return new Vec3(point.x(), point.y(), point.z());
    }

    /**
     * Creates the builder of a triangle.
     *
     * @param triangle the triangle
     * @return the builder
     */
    private static TriangleBuilder triangleBuilder(MeshData.Triangle triangle) {
        return new TriangleBuilder(
                pointBuilder(triangle.v0()),
                pointBuilder(triangle.v1()),
                pointBuilder(triangle.v2()),
                pointBuilder(triangle.normal()));
    }

    /**
     * Creates the builder of a point.
     *
     * @param point the point
     * @return the builder
     */
    private static Vec3Builder pointBuilder(MeshData.Point point) {
        return new Vec3Builder(point.x(), point.y(), point.z());
    }
}
