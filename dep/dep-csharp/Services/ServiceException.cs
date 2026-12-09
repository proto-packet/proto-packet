using System;

namespace ProtoPacket.Services;

/// <summary>
/// The error of a call of a service, with its reason and a detail.
/// </summary>
/// <remarks>
/// The message is the status of the reason and the detail. (ex: <c>400 Bad Request: why</c>)
/// </remarks>
public sealed class ServiceException : Exception
{
    /// <summary>
    /// Creates a new internal server error.
    /// </summary>
    public ServiceException()
        : this(ServiceErrorReason.InternalServerError)
    {
    }

    /// <summary>
    /// Creates a new internal server error with the detail <paramref name="message"/>.
    /// </summary>
    public ServiceException(string message)
        : this(ServiceErrorReason.InternalServerError, message)
    {
    }

    /// <summary>
    /// Creates a new internal server error with a detail and the exception that caused it.
    /// </summary>
    public ServiceException(string message, Exception innerException)
        : this(ServiceErrorReason.InternalServerError, message, innerException)
    {
    }

    /// <summary>
    /// Creates a new exception with the <paramref name="reason"/>.
    /// </summary>
    public ServiceException(ServiceErrorReason reason)
        : this(reason, null)
    {
    }

    /// <summary>
    /// Creates a new exception with a reason and a <paramref name="detail"/>, which says more.
    /// </summary>
    public ServiceException(ServiceErrorReason reason, string? detail)
        : base(Describe(reason, detail))
    {
        Reason = reason;
        Detail = detail;
    }

    /// <summary>
    /// Creates a new exception with a reason, a detail and the exception that caused it.
    /// </summary>
    public ServiceException(ServiceErrorReason reason, string? detail, Exception? innerException)
        : base(Describe(reason, detail), innerException)
    {
        Reason = reason;
        Detail = detail;
    }

    /// <summary>
    /// Gets the reason.
    /// </summary>
    public ServiceErrorReason Reason { get; }

    /// <summary>
    /// Gets the detail, which says more than the reason. (ex: why a request is bad)
    /// </summary>
    public string? Detail { get; }

    /// <summary>
    /// Gets the message of the <paramref name="reason"/> and the <paramref name="detail"/>.
    /// </summary>
    private static string Describe(ServiceErrorReason reason, string? detail)
    {
        return detail is null ? reason.Text : $"{reason.Text}: {detail}";
    }
}
