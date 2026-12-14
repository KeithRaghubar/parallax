//! Reading the frame log written by the Vulkan layer.
//!
//! The fixture is shared with the layer crate, whose own tests assert that it
//! writes exactly these bytes. That file is the only coupling between the two.

use parallax_bench::layer_log::{
    parse, present_call_intervals, report, FrameRecord, Header, LayerLog,
};

const FIXTURE: &str = include_str!("data/layer-log-v1.jsonl");

const SEC: u64 = 1_000_000_000;
const MS: u64 = 1_000_000;

fn frame(swapchain: u64, t_ns: u64) -> FrameRecord {
    FrameRecord { swapchain, t_ns }
}

fn log(frames: Vec<FrameRecord>, dropped: Option<u64>) -> LayerLog {
    LayerLog {
        header: Header {
            version: 1,
            process: "app".into(),
            pid: 1,
            device: "gpu".into(),
            driver_version: 1,
        },
        frames,
        dropped,
    }
}

/// Frames 10 ms apart whose first 2 s are warmup, leaving `n` usable intervals.
fn log_with_usable_intervals(n: u64) -> LayerLog {
    log(
        (0..=200 + n).map(|i| frame(1, i * 10 * MS)).collect(),
        Some(0),
    )
}

#[test]
fn parses_v1_fixture() {
    let log = parse(FIXTURE).unwrap();
    assert_eq!(log.header.process, "vkcube");
    assert_eq!(log.header.pid, 4242);
    assert_eq!(log.header.device, "Test GPU");
    assert_eq!(log.header.driver_version, 7);
    assert_eq!(log.frames.len(), 2);
    assert_eq!(log.dropped, Some(0));

    let series = present_call_intervals(&log, 0.0);
    assert_eq!(series.len(), 1);
    assert_eq!(series[0].swapchain, 10);
    assert_eq!(series[0].intervals_ms, [16.0]);
}

#[test]
fn killed_app_log_is_readable() {
    let mut text = FIXTURE.replace("{\"kind\":\"end\",\"dropped\":0}\n", "");
    text.push_str("{\"kind\":\"fra");
    let log = parse(&text).unwrap();
    assert_eq!(log.frames.len(), 2);
    assert_eq!(log.dropped, None);
}

#[test]
fn corrupt_middle_line_is_an_error() {
    let mut lines: Vec<&str> = FIXTURE.lines().collect();
    lines.insert(2, "garbage");
    let err = parse(&(lines.join("\n") + "\n")).unwrap_err();
    assert!(format!("{err:#}").contains("line 3"), "{err:#}");
}

#[test]
fn corrupt_last_line_is_an_error_when_terminated() {
    let err = parse(&format!("{FIXTURE}garbage\n")).unwrap_err();
    assert!(format!("{err:#}").contains("line 5"), "{err:#}");
}

#[test]
fn unknown_version_is_an_error() {
    // A future version may drop fields we require, so the version has to be
    // reported even when the rest of the header no longer parses.
    let err = parse("{\"kind\":\"header\",\"version\":2}\n").unwrap_err();
    assert!(format!("{err:#}").contains("version 2"), "{err:#}");
}

#[test]
fn missing_header_is_an_error() {
    let headless: String = FIXTURE.lines().skip(1).map(|l| format!("{l}\n")).collect();
    for text in ["", "{\"kind\":\"hea", &headless] {
        let err = parse(text).unwrap_err();
        assert!(format!("{err:#}").contains("header"), "{text:?}: {err:#}");
    }
}

#[test]
fn warmup_runs_once_from_first_frame_in_log() {
    // A resize replaces the swapchain. The GPU is already warm by then, so the
    // replacement must not lose another two seconds.
    let frames = [(1, 0), (1, 1), (1, 2), (1, 3), (2, 4), (2, 5)];
    let log = log(
        frames.iter().map(|&(s, t)| frame(s, t * SEC)).collect(),
        Some(0),
    );
    let series = present_call_intervals(&log, 2.0);
    assert_eq!(series.len(), 2);
    assert_eq!((series[0].swapchain, series[1].swapchain), (1, 2));
    assert_eq!(series[0].intervals_ms, [1000.0]);
    assert_eq!(series[1].intervals_ms, [1000.0]);
}

#[test]
fn interleaved_swapchains_stay_separate() {
    let frames = (0..10)
        .flat_map(|i| [frame(1, i * 10 * MS), frame(2, i * 10 * MS + 3 * MS)])
        .collect();
    let series = present_call_intervals(&log(frames, Some(0)), 0.0);
    assert_eq!(series.len(), 2);
    for s in &series {
        assert_eq!(s.intervals_ms, [10.0; 9]);
    }
}

#[test]
fn report_refuses_when_frames_dropped() {
    let mut log = log_with_usable_intervals(500);
    log.dropped = Some(3);
    let err = report(&log).unwrap_err().to_string();
    assert!(err.contains('3') && err.contains("dropped"), "{err}");
}

#[test]
fn report_warns_when_drop_count_unknown() {
    let mut log = log_with_usable_intervals(500);
    log.dropped = None;
    let text = report(&log).unwrap();
    assert!(text.contains("dropped count unknown"), "{text}");
    assert!(text.contains("median"), "{text}");
}

#[test]
fn short_run_says_so() {
    let one_second = (0..=100).map(|i| frame(1, i * 10 * MS)).collect();
    for frames in [vec![], one_second] {
        let text = report(&log(frames, Some(0))).unwrap();
        assert!(text.contains("not enough frames"), "{text}");
        assert!(!text.contains("NaN"), "{text}");
    }
}

#[test]
fn report_omits_unsupported_tail() {
    let text = report(&log_with_usable_intervals(500)).unwrap();
    let line = |label: &str| {
        text.lines()
            .find(|l| l.trim_start().starts_with(label))
            .unwrap_or_else(|| panic!("no {label:?} line in {text}"))
            .to_string()
    };
    assert!(line("p99 ").contains("10.000 ms"), "{text}");
    assert!(line("p99.9 ").contains("needs 1000 frames"), "{text}");

    let text = report(&log_with_usable_intervals(1000)).unwrap();
    assert!(!text.contains("needs"), "{text}");
}

#[test]
fn report_is_labelled() {
    let text = report(&log_with_usable_intervals(1000)).unwrap();
    assert!(text.contains("present-call interval"), "{text}");
    assert!(!text.to_lowercase().contains("fps"), "{text}");
}
