using System;

namespace ProtoPacket.Services;

/// <summary>
/// The error of a call of a client, with its kind.
/// </summary>
/// <remarks>
/// The error of a service is the inner exception of the <c>Service</c> kind.
/// </remarks>
public sealed class ClientException : Exception
{
    /// <summary>
    /// Creates a new transport error.
    /// </summary>
    public ClientException()
        : this(ClientErrorKind.Transport, "the call failed")
    {
    }

    /// <summary>
    /// Creates a new transport error with the <paramref name="message"/>.
    /// </summary>
    public ClientException(string message)
        : this(ClientErrorKind.Transport, message)
    {
    }

    /// <summary>
    /// Creates a new transport error with a message and the exception that caused it.
    /// </summary>
    public ClientException(string message, Exception innerException)
        : this(ClientErrorKind.Transport, message, innerException)
    {
    }

    /// <summary>
    /// Creates a new error of the <c>Service</c> kind with the <paramref name="error"/>.
    /// </summary>
    public ClientException(ServiceException error)
        : this(ClientErrorKind.Service, Describe(error), error)
    {
    }

    /// <summary>
    /// Creates a new exception with a kind and a message.
    /// </summary>
    public ClientException(ClientErrorKind kind, string message)
        : base(message)
    {
        Kind = kind;
    }

    /// <summary>
    /// Creates a new exception with a kind, a message and the exception that caused it.
    /// </summary>
    public ClientException(ClientErrorKind kind, string message, Exception? innerException)
        : base(message, innerException)
    {
        Kind = kind;
    }

    /// <summary>
    /// Gets the kind.
    /// </summary>
    public ClientErrorKind Kind { get; }

    /// <summary>
    /// Gets the error of the service, if the service answered with one.
    /// </summary>
    public ServiceException? ServiceError =>
        Kind == ClientErrorKind.Service ? InnerException as ServiceException : null;

    /// <summary>
    /// Gets the message of the <paramref name="error"/> of a service.
    /// </summary>
    private static string Describe(ServiceException error)
    {
        ArgumentNullException.ThrowIfNull(error);
        return error.Message;
    }
}
