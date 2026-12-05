//! The services the fuzz targets share.

use proto_packet::service::{Format, Service, ServiceError, ServiceErrorReason};
use proto_packet_test::enums::colors::Color;
use proto_packet_test::services::{GreetRequest, GreetResponse, Greeter, Names, Silent};
use proto_packet_test::structs::nested::Point;
use std::future::Future;
use std::num::NonZeroU16;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// The greeter of the fuzz targets.
pub struct FuzzGreeter;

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

/// The service with calls named like keywords & like functions of the fuzz targets.
pub struct FuzzNames;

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

/// The service without calls of the fuzz targets.
pub struct FuzzSilent;

impl Silent for FuzzSilent {}

/// Runs the `future` to its end.
///
/// # Panics
/// Panics if the future waits, which the futures of the fuzz targets never do.
pub fn run<F>(future: F) -> F::Output
where
    F: Future,
{
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the future waits"),
    }
}

/// Handles the `call` of the `service` with the `request` in the `format`.
pub fn handle<S>(
    service: &S,
    call: &str,
    format: Format,
    request: &[u8],
) -> Result<Vec<u8>, ServiceError>
where
    S: Service,
{
    run(service.handle(call, format, request))
}
