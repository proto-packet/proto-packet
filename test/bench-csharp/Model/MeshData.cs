using System;
using System.Collections.Generic;
using System.Globalization;
using static ProtoPacket.Bench.Model.Checksum;

namespace ProtoPacket.Bench.Model;

/// <summary>
/// A point.
/// </summary>
internal readonly record struct Vec3Data(float X, float Y, float Z);

/// <summary>
/// A triangle of 3 points and its normal.
/// </summary>
internal readonly record struct TriangleData(Vec3Data V0, Vec3Data V1, Vec3Data V2, Vec3Data Normal);

/// <summary>
/// A mesh, which is a list of fixed-size records of floats.
/// </summary>
/// <param name="Triangles">The triangles of the mesh.</param>
internal sealed record MeshData(List<TriangleData> Triangles) : IDataset
{
    /// <inheritdoc/>
    public string Title => string.Create(CultureInfo.InvariantCulture, $"mesh, {Triangles.Count:N0} triangles");

    /// <summary>
    /// Creates the dataset of <paramref name="count"/> triangles.
    /// </summary>
    public static MeshData Create(int count)
    {
        Rng rng = new Rng(0xD1B5_4A32_D192_ED03);
        List<TriangleData> triangles = new List<TriangleData>(count);
        for (int index = 0; index < count; index++)
        {
            Vec3Data v0 = Point(rng);
            Vec3Data v1 = Point(rng);
            Vec3Data v2 = Point(rng);
            triangles.Add(new TriangleData(v0, v1, v2, Point(rng)));
        }
        return new MeshData(triangles);
    }

    /// <inheritdoc/>
    public ulong Checksum()
    {
        ulong h = Mix(Seed, (ulong)Triangles.Count);
        foreach (TriangleData triangle in Triangles)
        {
            h = MixPoint(h, triangle.V0.X, triangle.V0.Y, triangle.V0.Z);
            h = MixPoint(h, triangle.V1.X, triangle.V1.Y, triangle.V1.Z);
            h = MixPoint(h, triangle.V2.X, triangle.V2.Y, triangle.V2.Z);
            h = MixPoint(h, triangle.Normal.X, triangle.Normal.Y, triangle.Normal.Z);
        }
        return h;
    }

    /// <inheritdoc/>
    public ulong ReadOne()
    {
        return BitConverter.SingleToUInt32Bits(Triangles[ReadIndex(Triangles.Count)].Normal.Z);
    }

    private static Vec3Data Point(Rng rng)
    {
        float x = rng.Float();
        float y = rng.Float();
        return new Vec3Data(x, y, rng.Float());
    }
}
