//! The layer inside a real Vulkan application, through the real loader.

mod common;

use common::{run_child, run_presenter, PresenterOpts};
use serde_json::Value;
use std::path::Path;
use std::process::Output;

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Every log in `dir`, as parsed lines. Parsed here rather than with the reader
/// in `parallax-bench`, because the crates share only the file format.
fn logs(dir: &Path) -> Vec<Vec<Value>> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|file| {
            std::fs::read_to_string(file.unwrap().path())
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect()
        })
        .collect()
}

fn frames(log: &[Value]) -> Vec<&Value> {
    log.iter().filter(|line| line["kind"] == "frame").collect()
}

fn times(log: &[Value]) -> Vec<u64> {
    frames(log)
        .iter()
        .map(|f| f["t_ns"].as_u64().unwrap())
        .collect()
}

#[track_caller]
fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}\n{}\n{}",
        output.status,
        stdout(output),
        stderr(output)
    );
}

/// Not a test: the application the other tests run, as a separate process.
#[test]
fn presenter_child() {
    if let Some(opts) = PresenterOpts::from_env() {
        common::presenter::run(&opts);
    }
}

/// Not a test: asks for a function whose extension was never enabled.
#[test]
fn no_swapchain_child() {
    if PresenterOpts::from_env().is_none() {
        return;
    }
    let app = common::presenter::App::new();
    let device = app.create_device(&[]);
    let present = unsafe {
        app.instance
            .get_device_proc_addr(device.handle(), c"vkQueuePresentKHR".as_ptr())
    };
    assert!(present.is_none(), "present offered without its extension");
    unsafe { device.destroy_device(None) };
    app.destroy();
    println!("checked");
}

#[test]
fn app_runs_unchanged_with_layer() {
    let output = run_presenter(&PresenterOpts::default());
    assert_success(&output);
    assert!(stdout(&output).contains("presented 30"));
}

#[test]
fn disabled_extension_stays_unavailable() {
    let output = run_child("no_swapchain_child", &PresenterOpts::default());
    assert_success(&output);
    assert!(stdout(&output).contains("checked"));
}

#[test]
fn logs_every_present() {
    let dir = tempfile::tempdir().unwrap();
    let output = run_presenter(&PresenterOpts {
        frames: 120,
        log_dir: Some(dir.path().into()),
        ..Default::default()
    });
    assert_success(&output);

    let logs = logs(dir.path());
    assert_eq!(logs.len(), 1);
    let log = &logs[0];
    let header = &log[0];
    assert_eq!(header["kind"], "header");
    assert_eq!(header["version"], 1);
    assert!(
        header["device"].as_str().unwrap().contains("llvmpipe"),
        "{header}"
    );
    assert!(!header["process"].as_str().unwrap().is_empty(), "{header}");

    let frames = frames(log);
    assert_eq!(frames.len(), 120);
    assert!(frames
        .iter()
        .all(|f| f["swapchain"] == frames[0]["swapchain"]));
    assert!(times(log).is_sorted_by(|a, b| a < b));

    let footer = log.last().unwrap();
    assert_eq!(footer["kind"], "end");
    assert_eq!(footer["dropped"], 0);
}

#[test]
fn planted_pause_is_visible() {
    let dir = tempfile::tempdir().unwrap();
    let output = run_presenter(&PresenterOpts {
        frames: 60,
        pause_at: Some(30),
        log_dir: Some(dir.path().into()),
        ..Default::default()
    });
    assert_success(&output);

    let times = times(&logs(dir.path())[0]);
    let intervals: Vec<u64> = times.windows(2).map(|w| w[1] - w[0]).collect();
    // intervals[i] ends at frame i + 1.
    let pause = intervals[29];
    assert!(pause >= 50_000_000, "{intervals:?}");
    assert_eq!(intervals.iter().max(), Some(&pause), "{intervals:?}");
}

#[test]
fn killed_app_leaves_readable_log() {
    let dir = tempfile::tempdir().unwrap();
    let output = run_presenter(&PresenterOpts {
        log_dir: Some(dir.path().into()),
        kill_self: true,
        ..Default::default()
    });
    assert!(!output.status.success());

    let logs = logs(dir.path());
    assert_eq!(logs.len(), 1);
    assert_eq!(frames(&logs[0]).len(), 30);
    assert!(logs[0].iter().all(|line| line["kind"] != "end"));
}

#[test]
fn two_devices_two_logs() {
    let dir = tempfile::tempdir().unwrap();
    let output = run_presenter(&PresenterOpts {
        frames: 10,
        devices: 2,
        log_dir: Some(dir.path().into()),
        ..Default::default()
    });
    assert_success(&output);

    let logs = logs(dir.path());
    assert_eq!(logs.len(), 2);
    for log in &logs {
        assert_eq!(frames(log).len(), 10);
    }
}

#[test]
fn unwritable_dir_does_not_affect_app() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let output = run_presenter(&PresenterOpts {
        log_dir: Some(file.path().join("logs")),
        ..Default::default()
    });
    assert_success(&output);
    assert!(stdout(&output).contains("presented 30"));
    let stderr = stderr(&output);
    assert_eq!(stderr.matches("parallax-layer:").count(), 1, "{stderr}");
}

#[test]
fn no_dir_means_no_recording() {
    let output = run_presenter(&PresenterOpts::default());
    assert_success(&output);
    let stderr = stderr(&output);
    assert!(!stderr.contains("parallax-layer:"), "{stderr}");
}

/// Drivers reuse the handle of a destroyed swapchain, so logging handles would
/// merge the series and count the time in between as one long interval.
#[test]
fn replaced_swapchains_are_told_apart() {
    let dir = tempfile::tempdir().unwrap();
    let output = run_presenter(&PresenterOpts {
        frames: 10,
        swapchains: 3,
        log_dir: Some(dir.path().into()),
        ..Default::default()
    });
    assert_success(&output);

    let logs = logs(dir.path());
    let swapchains: Vec<u64> = frames(&logs[0])
        .iter()
        .map(|f| f["swapchain"].as_u64().unwrap())
        .collect();
    assert_eq!(swapchains, [[1; 10], [2; 10], [3; 10]].concat());
}

/// With a layer below, a chain link we failed to advance is no longer harmless.
#[test]
fn works_above_another_layer() {
    let dir = tempfile::tempdir().unwrap();
    let output = run_presenter(&PresenterOpts {
        log_dir: Some(dir.path().into()),
        stacked: true,
        ..Default::default()
    });
    assert_success(&output);

    let logs = logs(dir.path());
    assert_eq!(logs.len(), 2);
    for log in &logs {
        assert_eq!(frames(log).len(), 30);
    }
}

#[test]
fn warning_to_closed_stderr_does_not_kill_app() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let output = run_presenter(&PresenterOpts {
        log_dir: Some(file.path().join("logs")),
        broken_stderr: true,
        ..Default::default()
    });
    assert_success(&output);
    assert!(stdout(&output).contains("presented 30"));
}
