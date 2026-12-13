using System;
using System.Buffers;
using System.Linq;
using ProtoPacket.Bench.Model;
using ProtoPacket.Bench.PpMessage.Mesh_;
using static ProtoPacket.Bench.Model.Checksum;

namespace ProtoPacket.Bench.Cases.Message;

/// <summary>
/// The mesh dataset, as a message with a list of structs, which is how a mesh that can get new fields is written.
/// </summary>
internal sealed class MeshMessage(MeshData data) : Case<MeshData, Mesh, MeshRef, MeshCodec>(data, "message", Native(data))
{
    /// <inheritdoc/>
    protected override Mesh ToNative(MeshData data)
    {
        return Native(data);
    }

    /// <inheritdoc/>
    protected override void WriteBuilder(MeshData data, IBufferWriter<byte> buffer)
    {
        new MeshBuilder
        {
            Triangles = BuildList<TriangleBuilder, TriangleBuilder>.Map(data.Triangles, static triangle => new TriangleBuilder
            {
                V0 = PointBuilder(triangle.V0),
                V1 = PointBuilder(triangle.V1),
                V2 = PointBuilder(triangle.V2),
                Normal = PointBuilder(triangle.Normal),
            }),
        }.Encode(buffer);
    }

    /// <inheritdoc/>
    protected override ulong Sum(MeshRef mesh)
    {
        if (mesh.Triangles is not { } triangles)
        {
            return Mix(Seed, 0);
        }
        ulong h = Mix(Seed, (ulong)triangles.Count);
        foreach (TriangleRef triangle in triangles)
        {
            h = SumPoint(h, triangle.V0);
            h = SumPoint(h, triangle.V1);
            h = SumPoint(h, triangle.V2);
            h = SumPoint(h, triangle.Normal);
        }
        return h;
    }

    /// <inheritdoc/>
    protected override ulong One(MeshRef mesh)
    {
        ListRef<Triangle, TriangleRef, TriangleCodec> triangles = mesh.Triangles!.Value;
        return BitConverter.SingleToUInt32Bits(triangles[ReadIndex(triangles.Count)].Normal.Z);
    }

    private static ulong SumPoint(ulong h, Vec3Ref point)
    {
        return MixPoint(h, point.X, point.Y, point.Z);
    }

    private static Vec3 Point(Vec3Data point)
    {
        return new Vec3 { X = point.X, Y = point.Y, Z = point.Z };
    }

    private static Vec3Builder PointBuilder(Vec3Data point)
    {
        return new Vec3Builder { X = point.X, Y = point.Y, Z = point.Z };
    }

    private static Mesh Native(MeshData data)
    {
        return new Mesh
        {
            Triangles =
            [
                .. data.Triangles.Select(static triangle => new Triangle
                {
                    V0 = Point(triangle.V0),
                    V1 = Point(triangle.V1),
                    V2 = Point(triangle.V2),
                    Normal = Point(triangle.Normal),
                }),
            ],
        };
    }
}
