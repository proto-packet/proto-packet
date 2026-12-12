using System.Globalization;
using System.Linq;
using static ProtoPacket.Bench.Model.Checksum;

namespace ProtoPacket.Bench.Model;

/// <summary>
/// A record of 32 optional fields, of which a few are present.
/// </summary>
/// <remarks>
/// It shows the cost of a value that has few of its fields, which is the usual shape of a value that can get new fields.
/// </remarks>
/// <param name="Fields">The 32 fields, by index.</param>
/// <param name="IsHighTags">Whether the fields have the tag numbers 101 to 132, which only a message has.</param>
internal sealed record WideData(uint?[] Fields, bool IsHighTags) : IDataset
{
    /// <summary>
    /// The index of the field that the <c>read one</c> measurement reads, which every dataset has.
    /// </summary>
    public const int ReadIndex = 19;

    /// <inheritdoc/>
    public string Title => string.Create(
        CultureInfo.InvariantCulture,
        $"{(IsHighTags ? "high tags" : "wide")}, {Fields.Count(value => value is not null)} of 32");

    /// <summary>
    /// Creates the dataset with <paramref name="present"/> fields: 2, 8 or 32.
    /// </summary>
    public static WideData Create(int present, bool isHighTags)
    {
        int[] indexes = present switch
        {
            2 => [4, 19],
            8 => [1, 2, 6, 10, 11, 19, 26, 30],
            _ => [.. Enumerable.Range(0, 32)],
        };
        uint?[] fields = new uint?[32];
        foreach (int index in indexes)
        {
            fields[index] = (uint)(index + 1) * 1_000_003;
        }
        return new WideData(fields, isHighTags);
    }

    /// <inheritdoc/>
    public ulong Checksum()
    {
        return MixOptions(Seed, Fields);
    }

    /// <inheritdoc/>
    public ulong ReadOne()
    {
        return Fields[ReadIndex] ?? 0;
    }
}
