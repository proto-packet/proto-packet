using static ProtoPacket.Bench.Model.Checksum;

namespace ProtoPacket.Bench.Model;

/// <summary>
/// The role of a user.
/// </summary>
internal enum RoleData
{
    Guest = 1,
    Member = 2,
    Admin = 3,
}

/// <summary>
/// A small record of mixed fields, which shows the cost of one value.
/// </summary>
internal sealed record SmallData(
    ulong Id,
    uint UserId,
    long Created,
    string Name,
    string Email,
    RoleData Role,
    bool Active,
    uint? Age) : IDataset
{
    /// <inheritdoc/>
    public string Title => "small";

    /// <summary>
    /// Creates the dataset.
    /// </summary>
    public static SmallData Create()
    {
        return new SmallData(
            0x0123_4567_89AB_CDEF,
            48_151_623,
            1_763_424_000_123,
            "Alice Johnson",
            "alice.johnson@example.com",
            RoleData.Member,
            true,
            34);
    }

    /// <inheritdoc/>
    public ulong Checksum()
    {
        ulong h = Seed;
        h = Mix(h, Id);
        h = Mix(h, UserId);
        h = Mix(h, (ulong)Created);
        h = MixText(h, Name);
        h = MixText(h, Email);
        h = Mix(h, (ulong)Role);
        h = Mix(h, Active ? 1UL : 0UL);
        return MixOption(h, Age);
    }

    /// <inheritdoc/>
    public ulong ReadOne()
    {
        return (ulong)Email.Length;
    }
}
