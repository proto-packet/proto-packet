//! The report of the measurements, as Markdown tables and as JSON.

use crate::harness::Record;
use std::fmt::Write;

/// A value of the report, from every run of the suite.
#[derive(Clone, Debug)]
pub struct Cell {
    pub dataset: &'static str,
    pub format: &'static str,
    pub metric: &'static str,
    pub unit: &'static str,

    /// The best value of the runs, which is the lowest.
    pub value: f64,

    /// How far apart the runs are, as a part of the best value. (ex: 0.05 is 5%)
    pub spread: f64,
}

/// The spread from which two values aren't told apart.
const NOISE: f64 = 0.10;

/// The metrics of the size table, with the title of each column.
const SIZES: [(&str, &str); 3] = [
    ("size", "bytes"),
    ("size lz4", "lz4"),
    ("size zstd", "zstd"),
];

/// The metrics of the time table, in the order of its columns.
const TIMES: [&str; 7] = [
    "encode",
    "decode",
    "decode trusted",
    "validate",
    "read all",
    "read all trusted",
    "read one",
];

/// Merges the `suites` of every run into one cell for each value.
///
/// # Panics
/// Panics if the runs didn't measure the same things in the same order.
pub fn merge(suites: &[Vec<Record>]) -> Vec<Cell> {
    let first: &Vec<Record> = &suites[0];
    first
        .iter()
        .enumerate()
        .map(|(index, record): (usize, &Record)| {
            let values: Vec<f64> = suites
                .iter()
                .map(|suite: &Vec<Record>| {
                    let other: &Record = &suite[index];
                    assert_eq!(
                        (other.dataset, other.format, other.metric),
                        (record.dataset, record.format, record.metric)
                    );
                    other.value
                })
                .collect();
            let low: f64 = values.iter().copied().fold(f64::INFINITY, f64::min);
            let high: f64 = values.iter().copied().fold(0.0, f64::max);
            Cell {
                dataset: record.dataset,
                format: record.format,
                metric: record.metric,
                unit: record.unit,
                value: low,
                spread: if low > 0.0 { (high - low) / low } else { 0.0 },
            }
        })
        .collect()
}

/// Gets the names of the `cells` that the `get` function gives, in the order they first appear.
fn names(cells: &[Cell], get: fn(&Cell) -> &'static str) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = Vec::default();
    for cell in cells {
        if !names.contains(&get(cell)) {
            names.push(get(cell));
        }
    }
    names
}

/// Finds the cell of the `dataset`, the `format` and the `metric`.
fn find<'a>(cells: &'a [Cell], dataset: &str, format: &str, metric: &str) -> Option<&'a Cell> {
    cells.iter().find(|cell: &&Cell| {
        cell.dataset == dataset && cell.format == format && cell.metric == metric
    })
}

/// Formats the nanoseconds `ns` with a unit that fits them.
pub fn time(ns: f64) -> String {
    if ns < 1_000.0 {
        format!("{ns:.1} ns")
    } else if ns < 1_000_000.0 {
        format!("{:.2} µs", ns / 1_000.0)
    } else {
        format!("{:.2} ms", ns / 1_000_000.0)
    }
}

/// Gets the name of the machine.
fn machine() -> String {
    std::process::Command::new("sysctl")
        .args(["-n", "machdep.cpu.brand_string"])
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|name: String| name.trim().to_string())
        .filter(|name: &String| !name.is_empty())
        .unwrap_or_else(|| std::env::consts::ARCH.to_string())
}

/// Writes the report of the `cells` as Markdown, where the suite ran the number of `runs`.
pub fn markdown(cells: &[Cell], runs: usize) -> String {
    let mut out: String = String::default();
    let _ = writeln!(out, "# Results\n");
    let _ = writeln!(out, "- Machine: {}", machine());
    let _ = writeln!(
        out,
        "- Each time is the median of the samples of a run, & the lowest of {runs} runs of the \
         whole suite."
    );
    let _ = writeln!(
        out,
        "- A `~` marks a time whose runs are more than {:.0}% apart. Times closer than that are \
         ties.",
        NOISE * 100.0
    );
    let _ = writeln!(
        out,
        "- An empty cell is something the format can't do. See the `README.md` for what each \
         column is.\n"
    );
    for dataset in names(cells, |cell: &Cell| cell.dataset) {
        let of_dataset: Vec<Cell> = cells
            .iter()
            .filter(|cell: &&Cell| cell.dataset == dataset)
            .cloned()
            .collect();
        let formats: Vec<&'static str> = names(of_dataset.as_slice(), |cell: &Cell| cell.format);
        let _ = writeln!(out, "## {dataset}\n");
        if find(cells, dataset, formats[0], "pipeline").is_some() {
            pipeline(&mut out, cells, dataset, formats.as_slice());
            continue;
        }

        let _ = writeln!(out, "### {dataset}: size\n");
        let titles: Vec<&str> = SIZES
            .iter()
            .map(|(_, title): &(&str, &str)| *title)
            .collect();
        let _ = writeln!(out, "| format | {} |", titles.join(" | "));
        let _ = writeln!(out, "|---|{}", "---:|".repeat(SIZES.len()));
        for format in &formats {
            let _ = write!(out, "| {format} |");
            for (metric, _) in SIZES {
                match find(cells, dataset, format, metric) {
                    Some(cell) => {
                        let _ = write!(out, " {} |", cell.value as u64);
                    }
                    None => {
                        let _ = write!(out, " |");
                    }
                }
            }
            let _ = writeln!(out);
        }

        let _ = writeln!(out, "\n### {dataset}: time for one value\n");
        let _ = writeln!(out, "| format | {} |", TIMES.join(" | "));
        let _ = writeln!(out, "|---|{}", "---:|".repeat(TIMES.len()));
        for format in &formats {
            if find(cells, dataset, format, "encode").is_none() {
                continue;
            }
            let _ = write!(out, "| {format} |");
            for metric in TIMES {
                match find(cells, dataset, format, metric) {
                    Some(cell) => {
                        let mark: &str = if cell.spread > NOISE { " ~" } else { "" };
                        let _ = write!(out, " {}{mark} |", time(cell.value));
                    }
                    None => {
                        let _ = write!(out, " |");
                    }
                }
            }
            let _ = writeln!(out);
        }

        let size: Option<f64> = find(cells, dataset, formats[0], "size").map(|cell| cell.value);
        if size.is_some_and(|size: f64| size >= 100_000.0) {
            let _ = writeln!(
                out,
                "\n### {dataset}: throughput in MB/s of the format's own encoded bytes\n"
            );
            let _ = writeln!(out, "| format | {} |", TIMES[..6].join(" | "));
            let _ = writeln!(out, "|---|{}", "---:|".repeat(6));
            for format in &formats {
                let (Some(size), Some(_)) = (
                    find(cells, dataset, format, "size"),
                    find(cells, dataset, format, "encode"),
                ) else {
                    continue;
                };
                let _ = write!(out, "| {format} |");
                for metric in &TIMES[..6] {
                    match find(cells, dataset, format, metric) {
                        Some(cell) => {
                            let _ = write!(out, " {:.0} |", size.value * 1_000.0 / cell.value);
                        }
                        None => {
                            let _ = write!(out, " |");
                        }
                    }
                }
                let _ = writeln!(out);
            }
        }
        let _ = writeln!(out);
    }
    out
}

/// The metrics of the pipeline table, in the order of its columns, after its bytes.
const PIPELINE: [&str; 4] = [
    "pipeline",
    "validate",
    "read, no check",
    "read & build, no check",
];

/// Writes the table of a dataset of the pipeline, whose time is for one input.
fn pipeline(out: &mut String, cells: &[Cell], dataset: &str, formats: &[&'static str]) {
    let _ = writeln!(out, "| format | bytes | {} |", PIPELINE.join(" | "));
    let _ = writeln!(out, "|---|---:|{}", "---:|".repeat(PIPELINE.len()));
    for format in formats {
        let size: u64 =
            find(cells, dataset, format, "size").map_or(0, |cell: &Cell| cell.value as u64);
        let _ = write!(out, "| {format} | {size} |");
        for metric in PIPELINE {
            match find(cells, dataset, format, metric) {
                Some(cell) => {
                    let mark: &str = if cell.spread > NOISE { " ~" } else { "" };
                    let _ = write!(out, " {}{mark} |", time(cell.value));
                }
                None => {
                    let _ = write!(out, " |");
                }
            }
        }
        let _ = writeln!(out);
    }
    let _ = writeln!(out);
}

/// Writes the `cells` as JSON, one object for each value.
pub fn json(cells: &[Cell]) -> String {
    let mut out: String = String::from("[\n");
    for (index, cell) in cells.iter().enumerate() {
        let comma: &str = if index + 1 < cells.len() { "," } else { "" };
        let _ = writeln!(
            out,
            "  {{\"dataset\": \"{}\", \"format\": \"{}\", \"metric\": \"{}\", \"value\": {:.3}, \
             \"unit\": \"{}\", \"spread\": {:.4}}}{comma}",
            cell.dataset, cell.format, cell.metric, cell.value, cell.unit, cell.spread
        );
    }
    out.push_str("]\n");
    out
}
