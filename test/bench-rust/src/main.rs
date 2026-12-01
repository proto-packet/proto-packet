//! Compares the speed & the size of ProtoPacket with other binary formats.
//!
//! See the `README.md` for how to run it & what each number means.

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
mod pp;
mod report;
mod setters;
mod sparse;

use crate::harness::{Harness, Record};
use crate::model::Model;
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

/// Runs the whole suite once.
fn run_suite(harness: &Harness, only: Option<&str>) -> Vec<Record> {
    let is_run = |name: &str| -> bool { only.is_none_or(|only: &str| only == name) };
    let mut records: Vec<Record> = Vec::default();
    if is_run("small") {
        run_dataset!(harness, &mut records, model::Small, SmallCodec);
    }
    if is_run("log") {
        run_dataset!(harness, &mut records, model::Log, LogCodec);
    }
    if is_run("mesh") {
        run_dataset!(harness, &mut records, model::Mesh, MeshCodec);
    }
    if is_run("order") {
        run_dataset!(harness, &mut records, model::Order, OrderCodec);
    }
    if is_run("wide") {
        run_dataset!(harness, &mut records, model::Wide<2>, Wide2Codec);
        run_dataset!(harness, &mut records, model::Wide<8>, Wide8Codec);
        run_dataset!(harness, &mut records, model::Wide<32>, Wide32Codec);
    }
    records
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg: &String| arg == "--build") {
        let harness: Harness = Harness::new(args.iter().any(|arg: &String| arg == "--quick"));
        print!("{}", build::run(&harness));
        return;
    }
    if args.iter().any(|arg: &String| arg == "--sparse") {
        let harness: Harness = Harness::new(args.iter().any(|arg: &String| arg == "--quick"));
        print!("{}", sparse::run(&harness));
        return;
    }
    if args.iter().any(|arg: &String| arg == "--compress") {
        let harness: Harness = Harness::new(args.iter().any(|arg: &String| arg == "--quick"));
        print!("{}", compress::run(&harness));
        return;
    }
    if args.iter().any(|arg: &String| arg == "--setters") {
        let harness: Harness = Harness::new(args.iter().any(|arg: &String| arg == "--quick"));
        print!("{}", setters::run(&harness));
        return;
    }
    if args.iter().any(|arg: &String| arg == "--experiments") {
        let harness: Harness = Harness::new(args.iter().any(|arg: &String| arg == "--quick"));
        println!("# Experiments\n");
        println!("Where the time of ProtoPacket goes. Each time is for one whole value.\n");
        println!("| measurement | time |");
        println!("|---|---:|");
        for (name, ns) in codec_pp::experiments::run(&harness) {
            println!("| {name} | {} |", report::time(ns));
        }
        return;
    }
    let is_quick: bool = args.iter().any(|arg: &String| arg == "--quick");
    let runs: usize = args
        .iter()
        .position(|arg: &String| arg == "--runs")
        .and_then(|index: usize| args.get(index + 1))
        .and_then(|value: &String| value.parse().ok())
        .unwrap_or(2);
    let json_path: Option<&String> = args
        .iter()
        .position(|arg: &String| arg == "--json")
        .and_then(|index: usize| args.get(index + 1));

    let only: Option<&str> = args
        .iter()
        .position(|arg: &String| arg == "--only")
        .and_then(|index: usize| args.get(index + 1))
        .map(String::as_str);

    let harness: Harness = Harness::new(is_quick);
    let mut suites: Vec<Vec<Record>> = Vec::with_capacity(runs);
    for run in 0..runs {
        eprintln!("run {} of {runs}", run + 1);
        suites.push(run_suite(&harness, only));
    }
    let cells: Vec<report::Cell> = report::merge(suites.as_slice());
    print!("{}", report::markdown(cells.as_slice(), runs));
    if let Some(json_path) = json_path {
        std::fs::write(json_path, report::json(cells.as_slice())).unwrap();
    }
}
