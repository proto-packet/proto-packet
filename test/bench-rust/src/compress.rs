//! The size and the speed of general compression on the encoded bytes of a format.

use crate::harness::{Codec, Harness};
use crate::model::{self, Model};
use crate::{codec_pp, codec_prost};
use std::hint::black_box;

/// Measures each compression on the `bytes`. Returns a row for each one: its name, the
/// compressed size, the nanoseconds to compress and the nanoseconds to decompress.
fn measure(harness: &Harness, bytes: &[u8]) -> Vec<(String, usize, f64, f64)> {
    let mut rows: Vec<(String, usize, f64, f64)> = Vec::default();

    let mut packed: Vec<u8> = vec![0; lz4_flex::block::get_maximum_output_size(bytes.len())];
    let len: usize = lz4_flex::block::compress_into(bytes, packed.as_mut_slice()).unwrap();
    let mut scratch: Vec<u8> = packed.clone();
    let mut restored: Vec<u8> = vec![0; bytes.len()];
    lz4_flex::block::decompress_into(&packed[..len], restored.as_mut_slice()).unwrap();
    assert_eq!(restored, bytes, "lz4");
    rows.push((
        "lz4".to_string(),
        len,
        harness.measure(|| {
            lz4_flex::block::compress_into(black_box(bytes), scratch.as_mut_slice()).unwrap()
        }),
        harness.measure(|| {
            lz4_flex::block::decompress_into(black_box(&packed[..len]), restored.as_mut_slice())
                .unwrap()
        }),
    ));
    assert_eq!(restored, bytes);

    for level in [-7, -3, 1, 3] {
        let mut compressor = zstd::bulk::Compressor::new(level).unwrap();
        let mut decompressor = zstd::bulk::Decompressor::new().unwrap();
        let mut packed: Vec<u8> = vec![0; zstd::zstd_safe::compress_bound(bytes.len())];
        let len: usize = compressor
            .compress_to_buffer(bytes, packed.as_mut_slice())
            .unwrap();
        let mut scratch: Vec<u8> = packed.clone();
        let mut restored: Vec<u8> = vec![0; bytes.len()];
        decompressor
            .decompress_to_buffer(&packed[..len], restored.as_mut_slice())
            .unwrap();
        assert_eq!(restored, bytes, "zstd {level}");
        rows.push((
            format!("zstd {level}"),
            len,
            harness.measure(|| {
                compressor
                    .compress_to_buffer(black_box(bytes), scratch.as_mut_slice())
                    .unwrap()
            }),
            harness.measure(|| {
                decompressor
                    .decompress_to_buffer(black_box(&packed[..len]), restored.as_mut_slice())
                    .unwrap()
            }),
        ));
        assert_eq!(restored, bytes);
    }
    rows
}

/// Adds the rows of the `bytes` of the `format` of the `dataset` to the `report`.
fn add(harness: &Harness, report: &mut String, dataset: &str, format: &str, bytes: &[u8]) {
    for (name, len, compress, decompress) in measure(harness, bytes) {
        report.push_str(&format!(
            "| {dataset} | {format} | {name} | {} | {len} | {} | {} |\n",
            bytes.len(),
            crate::report::time(compress),
            crate::report::time(decompress),
        ));
    }
}

/// Runs the measurements of a dataset.
macro_rules! dataset {
    ($harness:expr, $report:expr, $model:ty, $codec:ident) => {{
        let model: $model = <$model>::create();
        let packet = codec_pp::message::$codec::new(&model);
        add(
            $harness,
            $report,
            <$model>::NAME,
            "proto-packet",
            packet.bytes(),
        );
        let protobuf = codec_prost::$codec::new(&model);
        add(
            $harness,
            $report,
            <$model>::NAME,
            "protobuf",
            protobuf.bytes(),
        );
    }};
}

/// Runs the measurements. Returns the report.
pub fn run(harness: &Harness) -> String {
    let mut report: String = String::from(
        "# Compression\n\n| dataset | format | compression | bytes | compressed | compress | decompress |\n|---|---|---|---:|---:|---:|---:|\n",
    );
    dataset!(harness, &mut report, model::Small, SmallCodec);
    dataset!(harness, &mut report, model::Wide<8>, Wide8Codec);
    dataset!(harness, &mut report, model::Order<20>, Order20Codec);
    dataset!(harness, &mut report, model::Log<10_000>, Log10kCodec);
    report
}
