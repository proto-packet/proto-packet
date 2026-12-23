//! Compares the speed and the size of ProtoPacket with other binary formats.
//!
//! See the `README.md` for how to run it and what each number means.

// the code `flatc` generates names the `alloc` crate from inside its module
extern crate alloc;

#[allow(dead_code, unused_imports, clippy::all)]
#[path = "capnp_gen/bench_capnp.rs"]
mod bench_capnp;
#[allow(dead_code, unused_imports, non_snake_case, deprecated, clippy::all)]
#[path = "fb_gen/bench_generated.rs"]
mod fb_gen;
#[allow(dead_code, unused, clippy::all)]
mod pp_message;
#[allow(dead_code, unused, clippy::all)]
mod pp_struct;

mod args;
mod build;
mod codec_bincode;
mod codec_capnp;
mod codec_fb;
mod codec_pp;
mod codec_prost;
mod codec_rkyv;
mod compress;
mod harness;
mod model;
mod pipeline;
mod pp;
mod report;
mod setters;
mod sparse;

use crate::args::Args;
use crate::harness::{Harness, Record};
use crate::model::Model;
use std::process::ExitCode;
use std::time::Instant;

/// Runs every codec of a dataset.
macro_rules! run_dataset {
    ($harness:expr, $records:expr, $model:ty, $codec:ident) => {{
        let model: $model = <$model>::create();
        let start: Instant = Instant::now();
        $harness.run::<$model, codec_pp::message::$codec>(&model, $records);
        $harness.run::<$model, codec_pp::structure::$codec>(&model, $records);
        $harness.run::<$model, codec_fb::$codec>(&model, $records);
        $harness.run::<$model, codec_capnp::$codec>(&model, $records);
        $harness.run::<$model, codec_prost::$codec>(&model, $records);
        $harness.run::<$model, codec_bincode::$codec>(&model, $records);
        $harness.run::<$model, codec_rkyv::$codec>(&model, $records);
        eprintln!(
            "  {} done in {:.1} s",
            <$model>::NAME,
            start.elapsed().as_secs_f64()
        );
    }};
}

/// Runs the codecs of a dataset whose formats have tag numbers.
macro_rules! run_tagged {
    ($harness:expr, $records:expr, $model:ty, $codec:ident) => {{
        let model: $model = <$model>::create();
        let start: Instant = Instant::now();
        $harness.run::<$model, codec_pp::message::$codec>(&model, $records);
        $harness.run::<$model, codec_prost::$codec>(&model, $records);
        eprintln!(
            "  {} done in {:.1} s",
            <$model>::NAME,
            start.elapsed().as_secs_f64()
        );
    }};
}

/// Runs the whole suite once.
fn run_suite(harness: &Harness, only: Option<&str>) -> Vec<Record> {
    let is_run = |name: &str| -> bool { only.is_none_or(|only: &str| only == name) };
    let mut records: Vec<Record> = Vec::default();
    if is_run("small") {
        run_dataset!(harness, &mut records, model::Small, SmallCodec);
    }
    if is_run("log") {
        run_dataset!(harness, &mut records, model::Log<1>, Log1Codec);
        run_dataset!(harness, &mut records, model::Log<100>, Log100Codec);
        run_dataset!(harness, &mut records, model::Log<10_000>, Log10kCodec);
    }
    if is_run("mesh") {
        run_dataset!(harness, &mut records, model::Mesh<100>, Mesh100Codec);
        run_dataset!(harness, &mut records, model::Mesh<10_000>, Mesh10kCodec);
        run_dataset!(harness, &mut records, model::Mesh<100_000>, Mesh100kCodec);
    }
    if is_run("order") {
        run_dataset!(harness, &mut records, model::Order<1>, Order1Codec);
        run_dataset!(harness, &mut records, model::Order<20>, Order20Codec);
        run_dataset!(harness, &mut records, model::Order<1_000>, Order1kCodec);
    }
    if is_run("wide") {
        run_dataset!(harness, &mut records, model::Wide<2>, Wide2Codec);
        run_dataset!(harness, &mut records, model::Wide<8>, Wide8Codec);
        run_dataset!(harness, &mut records, model::Wide<32>, Wide32Codec);
    }
    if is_run("high") {
        run_tagged!(harness, &mut records, model::HighTags<2>, HighTags2Codec);
        run_tagged!(harness, &mut records, model::HighTags<8>, HighTags8Codec);
        run_tagged!(harness, &mut records, model::HighTags<32>, HighTags32Codec);
    }
    if is_run("pipeline") {
        pipeline::run(harness, &mut records);
    }
    records
}

/// Prints the report of the experiments.
fn print_experiments(harness: &Harness) {
    println!("# Experiments\n");
    println!("Where the time of ProtoPacket goes. Each time is for one whole value.\n");
    println!("| measurement | time |");
    println!("|---|---:|");
    for (name, ns) in codec_pp::experiments::run(harness) {
        println!("| {name} | {} |", report::time(ns));
    }
}

/// Runs the whole suite as many times as the `args` say, and prints its report.
fn print_suite(harness: &Harness, args: &Args) {
    let mut suites: Vec<Vec<Record>> = Vec::with_capacity(args.runs);
    for run in 0..args.runs {
        eprintln!("run {} of {}", run + 1, args.runs);
        suites.push(run_suite(harness, args.only.as_deref()));
    }
    let cells: Vec<report::Cell> = report::merge(suites.as_slice());
    print!("{}", report::markdown(cells.as_slice(), args.runs));
    if let Some(json_path) = &args.json_path {
        std::fs::write(json_path, report::json(cells.as_slice())).unwrap();
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Args = match Args::parse(args.as_slice()) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("{error}\nsee the `README.md` for the arguments");
            return ExitCode::from(2);
        }
    };
    let harness: Harness = Harness::new(args.is_quick);
    match args.report.as_deref() {
        Some("--build") => print!("{}", build::run(&harness)),
        Some("--sparse") => print!("{}", sparse::run(&harness)),
        Some("--compress") => print!("{}", compress::run(&harness)),
        Some("--setters") => print!("{}", setters::run(&harness)),
        Some(_) => print_experiments(&harness),
        None => print_suite(&harness, &args),
    }
    ExitCode::SUCCESS
}
