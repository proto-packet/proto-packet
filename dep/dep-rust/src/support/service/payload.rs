use crate::Error;
use crate::io::{Element, decode, encode_to_vec};
use crate::service::{Format, ServiceError, ServiceErrorReason};

/// Decodes the `request` of a call in the `format`, for a type without serde forms.
///
/// # Errors
/// - `BadRequest`: the `request` isn't a valid value of the type.
/// - `UnsupportedMediaType`: the `format` isn't binary.
pub fn decode_request<T>(format: Format, request: &[u8]) -> Result<T, ServiceError>
where
    T: Element,
{
    match format {
        Format::Binary => decode(request).map_err(|error: Error| {
            ServiceError::from(ServiceErrorReason::BadRequest).with_message(error.to_string())
        }),
        Format::Json => Err(ServiceErrorReason::UnsupportedMediaType.into()),
    }
}

/// Encodes the `response` of a call in the `format`, for a type without serde forms.
///
/// # Errors
/// - `InternalServerError`: the `response` can't be encoded.
/// - `UnsupportedMediaType`: the `format` isn't binary.
pub fn encode_response<T>(format: Format, response: &T) -> Result<Vec<u8>, ServiceError>
where
    T: Element,
{
    match format {
        Format::Binary => encode_to_vec(response).map_err(|error: Error| {
            ServiceError::from(ServiceErrorReason::InternalServerError)
                .with_message(error.to_string())
        }),
        Format::Json => Err(ServiceErrorReason::UnsupportedMediaType.into()),
    }
}

/// Decodes the `request` of a call in the `format`, for a type with serde forms.
///
/// # Errors
/// - `BadRequest`: the `request` isn't a valid value of the type.
/// - `UnsupportedMediaType`: the feature of the `format` isn't enabled.
#[cfg(feature = "serde")]
pub fn decode_serial_request<T>(format: Format, request: &[u8]) -> Result<T, ServiceError>
where
    T: Element + crate::serial::Serial,
{
    match format {
        Format::Binary => decode_request(format, request),
        #[cfg(feature = "json")]
        Format::Json => serde_json::from_slice(request)
            .map(crate::serial::De::into_value)
            .map_err(|error: serde_json::Error| {
                ServiceError::from(ServiceErrorReason::BadRequest).with_message(error.to_string())
            }),
        #[cfg(not(feature = "json"))]
        Format::Json => Err(ServiceErrorReason::UnsupportedMediaType.into()),
    }
}

/// Encodes the `response` of a call in the `format`, for a type with serde forms.
///
/// # Errors
/// - `InternalServerError`: the `response` can't be encoded.
/// - `UnsupportedMediaType`: the feature of the `format` isn't enabled.
#[cfg(feature = "serde")]
pub fn encode_serial_response<T>(format: Format, response: &T) -> Result<Vec<u8>, ServiceError>
where
    T: Element + crate::serial::Serial,
{
    match format {
        Format::Binary => encode_response(format, response),
        #[cfg(feature = "json")]
        Format::Json => serde_json::to_vec(&crate::serial::Ser::new(response)).map_err(
            |error: serde_json::Error| {
                ServiceError::from(ServiceErrorReason::InternalServerError)
                    .with_message(error.to_string())
            },
        ),
        #[cfg(not(feature = "json"))]
        Format::Json => Err(ServiceErrorReason::UnsupportedMediaType.into()),
    }
}
