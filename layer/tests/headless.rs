//! The layer inside a real Vulkan application, through the real loader.

mod common;

use common::{run_child, run_presenter, PresenterOpts};
use std::process::Output;

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[track_caller]
fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}\n{}\n{}",
        output.status,
        stdout(output),
        String::from_utf8_lossy(&output.stderr)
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
