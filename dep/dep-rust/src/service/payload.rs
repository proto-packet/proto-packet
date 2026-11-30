use crate::DecodeError;
use crate::io::Element;
use crate::service::{Format, ServiceError, ServiceErrorReason};

/// Decodes the `request` of a call in the `format`, for a type without serde forms.
///
/// # Errors
/// Returns a `BadRequest` error if the `request` isn't a valid value of the type, & an
/// `UnsupportedMediaType` error if the `format` isn't binary.
pub fn decode_request<T>(format: Format, request: &[u8]) -> Result<T, ServiceError>
where
    T: Element,
{
    match format {
        Format::Binary => match T::validate_element(request) {
            Ok(()) => Ok(T::decode_element(unsafe {
                T::read_element_unchecked(request)
            })),
            Err(_) => Err(ServiceErrorReason::BadRequest.into()),
        },
        Format::Json => Err(ServiceErrorReason::UnsupportedMediaType.into()),
    }
}

/// Encodes the `response` of a call in the `format`, for a type without serde forms.
///
/// # Errors
/// Returns an `InternalServerError` error if the `response` can't be encoded, & an
/// `UnsupportedMediaType` error if the `format` isn't binary.
pub fn encode_response<T>(format: Format, response: &T) -> Result<Vec<u8>, ServiceError>
where
    T: Element,
{
    match format {
        Format::Binary => {
            let len: usize = response.element_len().map_err(|_: DecodeError| {
                ServiceError::from(ServiceErrorReason::InternalServerError)
            })?;
            let mut bytes: Vec<u8> = vec![0; len];
            let written: usize = unsafe { response.encode_element_unchecked(bytes.as_mut_slice()) };
            debug_assert_eq!(written, len);
            Ok(bytes)
        }
        Format::Json => Err(ServiceErrorReason::UnsupportedMediaType.into()),
    }
}

/// Decodes the `request` of a call in the `format`, for a type with serde forms.
///
/// # Errors
/// Returns a `BadRequest` error if the `request` isn't a valid value of the type, & an
/// `UnsupportedMediaType` error if the feature of the `format` isn't enabled.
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
            .map_err(|_: serde_json::Error| ServiceErrorReason::BadRequest.into()),
        #[cfg(not(feature = "json"))]
        Format::Json => Err(ServiceErrorReason::UnsupportedMediaType.into()),
    }
}

/// Encodes the `response` of a call in the `format`, for a type with serde forms.
///
/// # Errors
/// Returns an `InternalServerError` error if the `response` can't be encoded, & an
/// `UnsupportedMediaType` error if the feature of the `format` isn't enabled.
#[cfg(feature = "serde")]
pub fn encode_serial_response<T>(format: Format, response: &T) -> Result<Vec<u8>, ServiceError>
where
    T: Element + crate::serial::Serial,
{
    match format {
        Format::Binary => encode_response(format, response),
        #[cfg(feature = "json")]
        Format::Json => serde_json::to_vec(&crate::serial::Ser::new(response))
            .map_err(|_: serde_json::Error| ServiceErrorReason::InternalServerError.into()),
        #[cfg(not(feature = "json"))]
        Format::Json => Err(ServiceErrorReason::UnsupportedMediaType.into()),
    }
}
