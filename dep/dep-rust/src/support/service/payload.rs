use crate::Error;
use crate::io::{Element, Source, decode, encode_to_vec};
use crate::service::{ClientError, Format, ServiceError, ServiceErrorReason};
use alloc::boxed::Box;
use alloc::string::ToString;
use alloc::vec::Vec;

/// Checks if the `format` is supported for a service without serde forms.
#[must_use]
pub const fn supports_format(format: Format) -> bool {
    matches!(format, Format::Binary)
}

/// Checks if the `format` is supported for a service with serde forms.
#[cfg(feature = "serde")]
#[must_use]
pub const fn supports_serial_format(format: Format) -> bool {
    match format {
        Format::Binary => true,
        Format::Json => cfg!(feature = "json"),
    }
}

/// Decodes the `request` of a call in the `format`, for a type without serde forms.
///
/// # Errors
/// - `BadRequest` when the `request` isn't a valid value of the type.
/// - `UnsupportedMediaType` when the `format` isn't binary.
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
/// - `InternalServerError` when the `response` can't be encoded.
/// - `UnsupportedMediaType` when the `format` isn't binary.
pub fn encode_response<T>(format: Format, response: &T) -> Result<Vec<u8>, ServiceError>
where
    T: Element,
{
    match format {
        Format::Binary => encode_to_vec(response)
            .map_err(|_| ServiceError::from(ServiceErrorReason::InternalServerError)),
        Format::Json => Err(ServiceErrorReason::UnsupportedMediaType.into()),
    }
}

/// Decodes the `request` of a call in the `format`, for a type with serde forms.
///
/// # Errors
/// - `BadRequest` when the `request` isn't a valid value of the type.
/// - `UnsupportedMediaType` when the feature of the `format` isn't enabled.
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
/// - `InternalServerError` when the `response` can't be encoded.
/// - `UnsupportedMediaType` when the feature of the `format` isn't enabled.
#[cfg(feature = "serde")]
pub fn encode_serial_response<T>(format: Format, response: &T) -> Result<Vec<u8>, ServiceError>
where
    T: Element + crate::serial::Serial,
{
    match format {
        Format::Binary => encode_response(format, response),
        #[cfg(feature = "json")]
        Format::Json => serde_json::to_vec(&crate::serial::Ser::new(response))
            .map_err(|_| ServiceError::from(ServiceErrorReason::InternalServerError)),
        #[cfg(not(feature = "json"))]
        Format::Json => Err(ServiceErrorReason::UnsupportedMediaType.into()),
    }
}

/// The text of a client error of JSON without the serde forms of the types.
const JSON_NEEDS_SERDE: &str = "JSON needs the serde forms of the types";

/// Encodes the `request` of a call of a client in the `format`, for a type without serde forms.
///
/// # Errors
/// Returns an `InvalidRequest` error if the `request` can't be encoded, or the `format` is JSON.
pub fn encode_client_request<S>(format: Format, request: &S) -> Result<Vec<u8>, ClientError>
where
    S: Source + ?Sized,
{
    match format {
        Format::Binary => encode_to_vec(request)
            .map_err(|error: Error| ClientError::InvalidRequest(Box::new(error))),
        Format::Json => Err(ClientError::InvalidRequest(JSON_NEEDS_SERDE.into())),
    }
}

/// Decodes the `response` of a call of a client in the `format`, for a type without serde forms.
///
/// # Errors
/// Returns an `InvalidResponse` error if the `response` isn't a valid value, or the `format` is JSON.
pub fn decode_client_response<T>(format: Format, response: &[u8]) -> Result<T, ClientError>
where
    T: Element,
{
    match format {
        Format::Binary => {
            decode(response).map_err(|error: Error| ClientError::InvalidResponse(Box::new(error)))
        }
        Format::Json => Err(ClientError::InvalidResponse(JSON_NEEDS_SERDE.into())),
    }
}

/// A borrowed client request that can be encoded in binary or serialized with serde.
#[cfg(feature = "serde")]
pub trait SerialRequest: Source {
    /// Serializes the request in its [crate::serial::Serial] form.
    ///
    /// # Errors
    /// Returns the error of the `serializer`.
    fn serialize_request<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer;
}

#[cfg(feature = "serde")]
impl<T> SerialRequest for T
where
    T: Element + crate::serial::Serial,
{
    fn serialize_request<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.serialize_serial(serializer)
    }
}

#[cfg(feature = "serde")]
impl SerialRequest for str {
    fn serialize_request<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self)
    }
}

#[cfg(feature = "serde")]
impl<T> SerialRequest for [T]
where
    T: Element + crate::serial::Serial,
{
    fn serialize_request<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        T::serialize_values(self, false, serializer)
    }
}

/// A borrowed [SerialRequest] that implements `serde::Serialize`.
#[cfg(all(feature = "serde", feature = "json"))]
#[must_use]
struct SerRequest<'a, T: ?Sized> {
    value: &'a T,
}

#[cfg(all(feature = "serde", feature = "json"))]
impl<T> serde::Serialize for SerRequest<'_, T>
where
    T: SerialRequest + ?Sized,
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.value.serialize_request(serializer)
    }
}

/// Encodes the `request` of a call of a client in the `format`, for a type with serde forms.
///
/// # Errors
/// Returns an `InvalidRequest` error if the `request` can't be encoded, or the feature of the
/// `format` isn't enabled.
#[cfg(feature = "serde")]
pub fn encode_serial_client_request<S>(format: Format, request: &S) -> Result<Vec<u8>, ClientError>
where
    S: SerialRequest + ?Sized,
{
    match format {
        Format::Binary => encode_client_request(format, request),
        #[cfg(feature = "json")]
        Format::Json => serde_json::to_vec(&SerRequest { value: request })
            .map_err(|error: serde_json::Error| ClientError::InvalidRequest(Box::new(error))),
        #[cfg(not(feature = "json"))]
        Format::Json => Err(ClientError::InvalidRequest(JSON_NEEDS_FEATURE.into())),
    }
}

/// Decodes the `response` of a call of a client in the `format`, for a type with serde forms.
///
/// # Errors
/// Returns an `InvalidResponse` error if the `response` isn't a valid value of the type, or the
/// feature of the `format` isn't enabled.
#[cfg(feature = "serde")]
pub fn decode_serial_client_response<T>(format: Format, response: &[u8]) -> Result<T, ClientError>
where
    T: Element + crate::serial::Serial,
{
    match format {
        Format::Binary => decode_client_response(format, response),
        #[cfg(feature = "json")]
        Format::Json => serde_json::from_slice(response)
            .map(crate::serial::De::into_value)
            .map_err(|error: serde_json::Error| ClientError::InvalidResponse(Box::new(error))),
        #[cfg(not(feature = "json"))]
        Format::Json => Err(ClientError::InvalidResponse(JSON_NEEDS_FEATURE.into())),
    }
}

/// The text of a client error of JSON without the `json` feature.
#[cfg(all(feature = "serde", not(feature = "json")))]
const JSON_NEEDS_FEATURE: &str = "JSON needs the `json` feature";
