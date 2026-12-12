namespace ProtoPacket.Bench.Model;

/// <summary>
/// The data of a dataset, as the plain values of a program that every form is built from.
/// </summary>
internal interface IDataset
{
    /// <summary>
    /// Gets the name of the dataset. (ex: <c>log, 100 entries</c>)
    /// </summary>
    string Title { get; }

    /// <summary>
    /// Folds every value of the dataset into a checksum.
    /// </summary>
    ulong Checksum();

    /// <summary>
    /// Gets the value that the <c>read one</c> measurement reads.
    /// </summary>
    ulong ReadOne();
}
