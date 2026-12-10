using System.Threading;
using System.Threading.Tasks;

namespace ProtoPacket.Services;

/// <summary>
/// An authorizer of the calls of services, which gets the context of a call from its request.
/// </summary>
/// <remarks>
/// The router runs it before the format is checked, so a call that isn't authorized isn't decoded.
/// </remarks>
/// <typeparam name="TContext">The context of a call.</typeparam>
public interface IAuthorizer<TContext>
{
    /// <summary>
    /// Authorizes the <paramref name="call"/> of the <paramref name="service"/>.
    /// </summary>
    /// <param name="service">The name of the service. (ex: <c>services.Greeter</c>)</param>
    /// <param name="call">The name of the call. (ex: <c>greet</c>)</param>
    /// <param name="request">The request, without its body.</param>
    /// <param name="cancellationToken">The token that cancels the call.</param>
    /// <returns>The context of the call.</returns>
    /// <exception cref="ServiceException">
    /// The call isn't authorized, like <c>Unauthorized</c> or <c>Forbidden</c>.
    /// </exception>
    Task<TContext> AuthorizeAsync(
        string service,
        string call,
        HttpRequestHead request,
        CancellationToken cancellationToken);
}
