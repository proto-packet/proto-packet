//! Checks any bytes as the request of each call of each generated service.

#![no_main]

use libfuzzer_sys::fuzz_target;
use proto_packet::io::Element;
use proto_packet::serial::Serial;
use proto_packet::service::{Format, Service, ServiceError, ServiceErrorReason};
use proto_packet::support::{decode_serial_request, encode_serial_response};
use proto_packet_test::enums::colors::Color;
use proto_packet_test::services::{
    GreetRequest, GreetResponse, Greeter, GreeterService, Names, NamesService, Silent,
    SilentService,
};
use proto_packet_test::structs::nested::Point;
use std::future::Future;
use std::num::NonZeroU16;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// The greeter of the fuzz target.
struct FuzzGreeter;

impl Greeter for FuzzGreeter {
    async fn greet(&self, request: GreetRequest) -> Result<GreetResponse, ServiceError> {
        let name: &str = request.name().ok_or(ServiceErrorReason::BadRequest)?;
        Ok(GreetResponse::default().with_greeting(Some(format!("Hello, {name}!"))))
    }

    async fn step(&self, request: Point) -> Result<Point, ServiceError> {
        let x: u32 = request.x().wrapping_add(1);
        Ok(Point::new(x, request.y().wrapping_add(1)))
    }

    async fn color(&self, request: u16) -> Result<Option<Color>, ServiceError> {
        Ok(NonZeroU16::new(request).map(Color::from_tag_number))
    }

    async fn sum(&self, request: Vec<u32>) -> Result<u64, ServiceError> {
        Ok(request.into_iter().map(u64::from).sum())
    }
}

/// The service with calls named like keywords & like functions of the fuzz target.
struct FuzzNames;

impl Names for FuzzNames {
    async fn r#type(&self, request: u32) -> Result<u32, ServiceError> {
        Ok(request.wrapping_add(1))
    }

    async fn self_(&self, request: u32) -> Result<u32, ServiceError> {
        Ok(request.wrapping_add(2))
    }

    async fn handle(&self, request: u32) -> Result<u32, ServiceError> {
        Ok(request.wrapping_add(3))
    }

    async fn new_(&self, request: u32) -> Result<u32, ServiceError> {
        Ok(request.wrapping_add(4))
    }
}

/// The service without calls of the fuzz target.
struct FuzzSilent;

impl Silent for FuzzSilent {}

/// Handles the `call` of the `service` with the `request` in the `format`.
///
/// # Panics
/// Panics if the service waits, which the services of the fuzz target never do.
fn handle<S>(
    service: &S,
    call: &str,
    format: Format,
    request: &[u8],
) -> Result<Vec<u8>, ServiceError>
where
    S: Service,
{
    let mut future = pin!(service.handle(call, format, request));
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(response) => response,
        Poll::Pending => panic!("the service waits"),
    }
}

/// Gets the reason of the error of the `response`.
fn reason(response: &Result<Vec<u8>, ServiceError>) -> Option<ServiceErrorReason> {
    response.as_ref().err().map(ServiceError::reason)
}

/// Checks the `bytes` as the request of the `call` of the `service`, in binary & in JSON.
///
/// # Note
/// - A request that isn't valid is a bad request.
/// - A binary request & the JSON of the request get the same response, or fail the same.
fn check_call<S, Request, Response>(service: &S, call: &str, bytes: &[u8])
where
    S: Service,
    Request: Element + Serial,
    Response: Element + Serial,
{
    let bad_request: Option<ServiceErrorReason> = Some(ServiceErrorReason::BadRequest);
    let json: Result<Vec<u8>, ServiceError> = handle(service, call, Format::Json, bytes);
    assert!(
        json.is_ok() || reason(&json) == bad_request,
        "{call}: {json:?}"
    );

    let binary: Result<Vec<u8>, ServiceError> = handle(service, call, Format::Binary, bytes);
    let Ok(request) = decode_serial_request::<Request>(Format::Binary, bytes) else {
        assert_eq!(reason(&binary), bad_request, "{call}");
        return;
    };
    let request: Vec<u8> = encode_serial_response(Format::Json, &request).unwrap();
    let json: Result<Vec<u8>, ServiceError> = handle(service, call, Format::Json, &request);
    assert_eq!(reason(&binary), reason(&json), "{call}");
    if let (Ok(binary), Ok(json)) = (binary, json) {
        let response: Response = decode_serial_request(Format::Binary, &binary).unwrap();
        let response: Vec<u8> = encode_serial_response(Format::Json, &response).unwrap();
        assert_eq!(response, json, "{call}");
    }
}

/// Checks the `bytes` as the name of a call of the `service`, & as the name of a format.
///
/// # Note
/// - A name that isn't a call of the service isn't found.
fn check_names<S>(service: &S, bytes: &[u8])
where
    S: Service,
{
    if let Ok(name) = std::str::from_utf8(bytes) {
        let _: Option<Format> = Format::from_name(name).or(Format::from_media_type(name));
        if !S::CALLS.contains(&name) {
            let not_found: Option<ServiceErrorReason> = Some(ServiceErrorReason::NotFound);
            for format in [Format::Binary, Format::Json] {
                assert_eq!(
                    reason(&handle(service, name, format, bytes)),
                    not_found,
                    "{name}"
                );
            }
        }
    }
}

fuzz_target!(|bytes: &[u8]| {
    let greeter: GreeterService<FuzzGreeter> = GreeterService::new(FuzzGreeter);
    for call in GreeterService::<FuzzGreeter>::CALLS {
        match *call {
            "greet" => check_call::<_, GreetRequest, GreetResponse>(&greeter, call, bytes),
            "step" => check_call::<_, Point, Point>(&greeter, call, bytes),
            "color" => check_call::<_, u16, Option<Color>>(&greeter, call, bytes),
            "sum" => check_call::<_, Vec<u32>, u64>(&greeter, call, bytes),
            _ => panic!("the call isn't checked: {call}"),
        }
    }
    check_names(&greeter, bytes);

    let names: NamesService<FuzzNames> = NamesService::new(FuzzNames);
    for call in NamesService::<FuzzNames>::CALLS {
        check_call::<_, u32, u32>(&names, call, bytes);
    }
    check_names(&names, bytes);

    check_names(&SilentService::new(FuzzSilent), bytes);
});
