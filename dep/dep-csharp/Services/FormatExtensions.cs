using System;
using System.Text;

namespace ProtoPacket.Services;

/// <summary>
/// The names and the media types of the formats.
/// </summary>
public static class FormatExtensions
{
    /// <summary>
    /// The formats, in the order their media types are matched.
    /// </summary>
    private static readonly Format[] Formats = [Format.Binary, Format.Json];

    /// <param name="format">The format.</param>
    extension(Format format)
    {
        /// <summary>
        /// Gets the name. (ex: <c>json</c>)
        /// </summary>
        /// <exception cref="ArgumentOutOfRangeException">The format isn't a case.</exception>
        public string Name
        {
            get
            {
                return format switch
                {
                    Format.Binary => "binary",
                    Format.Json => "json",
                    _ => throw new ArgumentOutOfRangeException(nameof(format)),
                };
            }
        }

        /// <summary>
        /// Gets the media type. (ex: <c>application/json</c>)
        /// </summary>
        /// <exception cref="ArgumentOutOfRangeException">The format isn't a case.</exception>
        public string MediaType
        {
            get
            {
                return format switch
                {
                    Format.Binary => "application/octet-stream",
                    Format.Json => "application/json",
                    _ => throw new ArgumentOutOfRangeException(nameof(format)),
                };
            }
        }

        /// <summary>
        /// Gets the format with the <paramref name="name"/>. (ex: <c>json</c>)
        /// </summary>
        public static Format? FromName(string name)
        {
            return name switch
            {
                "binary" => Format.Binary,
                "json" => Format.Json,
                _ => null,
            };
        }

        /// <summary>
        /// Gets the format with the <paramref name="mediaType"/>. (ex: <c>application/json</c>)
        /// </summary>
        /// <remarks>
        /// The parameters of the media type are ignored, and so is its case.
        /// </remarks>
        public static Format? FromMediaType(string mediaType)
        {
            ArgumentNullException.ThrowIfNull(mediaType);
            ReadOnlySpan<char> essence = mediaType.AsSpan();
            int end = essence.IndexOf(';');
            if (end >= 0)
            {
                essence = essence[..end];
            }
            essence = essence.Trim();
            foreach (Format candidate in Formats)
            {
                if (Ascii.EqualsIgnoreCase(essence, candidate.MediaType))
                {
                    return candidate;
                }
            }
            return null;
        }
    }
}
