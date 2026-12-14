//! Runs a small Vulkan application with the layer enabled.
//!
//! The test binary re-executes itself as that application, because the Vulkan
//! loader reads its configuration from the environment of the whole process.
//! Everything runs on lavapipe with a headless surface: no GPU, no display.

pub mod presenter;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

pub const LAYER_NAME: &str = "VK_LAYER_PARALLAX_frames";
pub const LIBRARY: &str = "libparallax_layer.so";
const COPY_NAME: &str = "VK_LAYER_PARALLAX_copy";

#[derive(Clone)]
pub struct PresenterOpts {
    /// Frames presented per swapchain.
    pub frames: u32,
    /// Swapchains to create per device, each replacing the last as a resize does.
    pub swapchains: u32,
    /// Sleep 50 ms before presenting this frame.
    pub pause_at: Option<u32>,
    /// Devices to create, one after another.
    pub devices: u32,
    /// Where the layer records; `None` leaves recording off.
    pub log_dir: Option<PathBuf>,
    /// Die by SIGKILL after the last frame instead of shutting down.
    pub kill_self: bool,
    /// Load a second copy of the layer below the first.
    pub stacked: bool,
    /// Give the application a stderr nobody reads, so writing raises SIGPIPE.
    pub broken_stderr: bool,
}

impl Default for PresenterOpts {
    fn default() -> Self {
        PresenterOpts {
            frames: 30,
            swapchains: 1,
            pause_at: None,
            devices: 1,
            log_dir: None,
            kill_self: false,
            stacked: false,
            broken_stderr: false,
        }
    }
}

impl PresenterOpts {
    /// What the parent passed, or `None` when this is an ordinary test run.
    pub fn from_env() -> Option<Self> {
        let var = |name: &str| std::env::var(format!("PARALLAX_TEST_{name}")).ok();
        Some(PresenterOpts {
            frames: var("FRAMES")?.parse().unwrap(),
            swapchains: var("SWAPCHAINS")?.parse().unwrap(),
            pause_at: var("PAUSE_AT").map(|v| v.parse().unwrap()),
            devices: var("DEVICES")?.parse().unwrap(),
            log_dir: None,
            kill_self: var("KILL_SELF").is_some(),
            ..Default::default()
        })
    }
}

/// Run the presenting application and return its output.
pub fn run_presenter(opts: &PresenterOpts) -> Output {
    run_child("presenter_child", opts)
}

/// Run one `#[test]` of this binary as a separate process with the layer on.
pub fn run_child(test: &str, opts: &PresenterOpts) -> Output {
    let manifest_dir = tempfile::tempdir().unwrap();
    write_manifest(manifest_dir.path(), LAYER_NAME, layer_library());
    let mut layers = LAYER_NAME.to_string();
    if opts.stacked {
        // A separate file, so the linker gives it its own code and state.
        let copy = manifest_dir.path().join("libparallax_layer_copy.so");
        std::fs::copy(layer_library(), &copy).unwrap();
        write_manifest(manifest_dir.path(), COPY_NAME, &copy);
        layers = format!("{LAYER_NAME}:{COPY_NAME}");
    }

    let mut child = Command::new(std::env::current_exe().unwrap());
    child
        .args(["--exact", test, "--nocapture"])
        .env("VK_DRIVER_FILES", lavapipe())
        .env("VK_LOADER_LAYERS_DISABLE", "~implicit~")
        .env("VK_ADD_LAYER_PATH", manifest_dir.path())
        .env("VK_INSTANCE_LAYERS", layers)
        .env_remove("VK_LAYER_PATH")
        .env_remove("PARALLAX_LAYER_DIR")
        .env("PARALLAX_TEST_FRAMES", opts.frames.to_string())
        .env("PARALLAX_TEST_SWAPCHAINS", opts.swapchains.to_string())
        .env("PARALLAX_TEST_DEVICES", opts.devices.to_string());
    if let Some(frame) = opts.pause_at {
        child.env("PARALLAX_TEST_PAUSE_AT", frame.to_string());
    }
    if let Some(dir) = &opts.log_dir {
        child.env("PARALLAX_LAYER_DIR", dir);
    }
    if opts.kill_self {
        child.env("PARALLAX_TEST_KILL_SELF", "1");
    }
    if opts.broken_stderr {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        child.stderr(writer);
    }
    child.output().unwrap()
}

fn lavapipe() -> PathBuf {
    let icd = std::env::var_os("PARALLAX_TEST_ICD")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/usr/share/vulkan/icd.d/lvp_icd.json".into());
    assert!(
        icd.exists(),
        "lavapipe not found: install vulkan-swrast (looked for {})",
        icd.display()
    );
    icd
}

fn write_manifest(dir: &Path, name: &str, library: &Path) {
    let manifest = serde_json::json!({
        "file_format_version": "1.2.0",
        "layer": {
            "name": name,
            "type": "GLOBAL",
            "library_path": library,
            "api_version": "1.4.303",
            "implementation_version": "1",
            "description": "parallax frame log",
        }
    });
    std::fs::write(dir.join(format!("{name}.json")), manifest.to_string()).unwrap();
}

/// Build the layer and ask cargo where it put it.
///
/// Guessing from `current_exe()` does not work: where libraries land relative
/// to test binaries differs between cargo versions. Building here also means
/// the test can never pass against a stale library.
fn layer_library() -> &'static Path {
    static LIBRARY_PATH: OnceLock<PathBuf> = OnceLock::new();
    LIBRARY_PATH.get_or_init(|| {
        let build = Command::new(env!("CARGO"))
            .args(["build", "-p", "parallax-layer", "--message-format=json"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .unwrap();
        assert!(
            build.status.success(),
            "{}",
            String::from_utf8_lossy(&build.stderr)
        );
        String::from_utf8(build.stdout)
            .unwrap()
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .filter(|message| message["reason"] == "compiler-artifact")
            .flat_map(|message| message["filenames"].as_array().cloned().unwrap_or_default())
            .filter_map(|file| file.as_str().map(PathBuf::from))
            .find(|file| file.ends_with(LIBRARY))
            .expect("cargo reported no layer library")
    })
}
