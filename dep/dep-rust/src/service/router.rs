use crate::service::{Format, Service, ServiceError, ServiceErrorReason};
use axum::Router;
use axum::body::Bytes;
use axum::extract::RawQuery;
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use std::sync::Arc;

/// The query parameter with the name of the format of a call.
const FORMAT_PARAM: &str = "fmt";

/// Creates the axum router of the `service`.
///
/// # Note
/// - Each call is a `POST` to `/{name}/{call}`. (ex: `/services.Greeter/greet`)
/// - The request is the body, & so is the response.
/// - The `fmt` query parameter is the format of the request & the response. (ex: `?fmt=json`)
/// - The format is binary without it.
/// - A format that isn't supported is `UnsupportedMediaType`.
/// - An error is its HTTP status, with its reason phrase as the body.
/// - The body limit is axum's default, so add a `DefaultBodyLimit` layer for larger calls.
///
/// # Panics
/// Panics if two calls have the same path, or if a name isn't a valid path segment.
pub fn router<S>(service: Arc<S>) -> Router
where
    S: Service + 'static,
{
    let mut router: Router = Router::new();
    for call in S::CALLS {
        let path: String = format!("/{}/{call}", S::NAME);
        let service: Arc<S> = service.clone();
        router = router.route(
            path.as_str(),
            axum::routing::post(move |RawQuery(query): RawQuery, request: Bytes| {
                handle_call(service.clone(), call, query, request)
            }),
        );
    }
    router
}

/// Handles the `call` of the `service` with the `query` & the `request`.
async fn handle_call<S>(
    service: Arc<S>,
    call: &'static str,
    query: Option<String>,
    request: Bytes,
) -> Response
where
    S: Service,
{
    let format: Format = match query_format(query.as_deref()) {
        Ok(format) => format,
        Err(error) => return error.into_response(),
    };
    match service.handle(call, format, &request).await {
        Ok(response) => (
            StatusCode::OK,
            [(CONTENT_TYPE, format.media_type())],
            response,
        )
            .into_response(),
        Err(error) => error.into_response(),
    }
}

/// Gets the format of the `query` of a call.
///
/// # Errors
/// Returns an `UnsupportedMediaType` error if the format has no name of a [Format].
fn query_format(query: Option<&str>) -> Result<Format, ServiceError> {
    let name: Option<&str> = query.and_then(|query: &str| {
        query.split('&').find_map(|param: &str| {
            param
                .strip_prefix(FORMAT_PARAM)
                .and_then(|rest: &str| rest.strip_prefix('='))
        })
    });
    match name {
        Some(name) => {
            Format::from_name(name).ok_or_else(|| ServiceErrorReason::UnsupportedMediaType.into())
        }
        None => Ok(Format::Binary),
    }
}
