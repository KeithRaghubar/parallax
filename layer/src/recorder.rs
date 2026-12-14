//! Writes the frame log from a background thread.
//!
//! Runs inside someone else's process, on threads whose timing is the thing
//! being measured. So [`Recorder::offer`] never blocks: when the writer falls
//! behind, the record is dropped and counted, and the reader decides what a
//! dropped count means.
//!
//! The format is pinned by `tests/data/layer-log-v1.jsonl` at the repository
//! root, which the reader in `parallax-bench` is tested against too.

use serde::Serialize;
use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const FORMAT_VERSION: u32 = 1;
const QUEUE_CAPACITY: usize = 4096;
const FLUSH_INTERVAL: Duration = Duration::from_secs(1);
const FINISH_TIMEOUT: Duration = Duration::from_secs(1);
/// Write early once this much is buffered, so an uncapped application does not
/// build up a second's worth of records.
const FLUSH_BYTES: usize = 64 * 1024;

pub struct DeviceInfo {
    pub process: String,
    pub pid: u32,
    pub device: String,
    pub driver_version: u32,
}

pub struct Frame {
    /// Which of the device's swapchains, numbered in creation order.
    pub swapchain: u64,
    pub t_ns: u64,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Line<'a> {
    Header {
        version: u32,
        process: &'a str,
        pid: u32,
        device: &'a str,
        driver_version: u32,
    },
    Frame {
        swapchain: u64,
        t_ns: u64,
    },
    End {
        dropped: u64,
    },
}

pub struct Recorder {
    frames: SyncSender<Frame>,
    dropped: Arc<AtomicU64>,
    /// Disconnects when the writer thread is done. The mutex only makes the
    /// recorder shareable between threads; `finish` is the one user.
    done: Mutex<Receiver<()>>,
    thread: JoinHandle<()>,
}

impl Recorder {
    /// Record to a new log in `dir`, creating the directory if needed.
    ///
    /// Only fails if no thread can be started. The log is opened on that thread
    /// because a dead network mount can block for ever, and because it is the
    /// one place where warning is safe: writing to a closed stderr raises
    /// SIGPIPE, which would kill an application that has not blocked it.
    pub fn start(dir: &Path, info: DeviceInfo) -> io::Result<Self> {
        // Resolved now, in case the application changes directory meanwhile.
        let dir = std::path::absolute(dir)?;
        let open = move |info: &DeviceInfo| {
            std::fs::create_dir_all(&dir)
                .and_then(|()| create_log(&dir, info))
                .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", dir.display())))
        };
        Self::spawn(open, QUEUE_CAPACITY, info)
    }

    fn spawn<W: Write>(
        open: impl FnOnce(&DeviceInfo) -> io::Result<W> + Send + 'static,
        capacity: usize,
        info: DeviceInfo,
    ) -> io::Result<Self> {
        let (frames, incoming) = mpsc::sync_channel(capacity);
        let (done_tx, done) = mpsc::channel();
        let dropped = Arc::new(AtomicU64::new(0));
        let thread = {
            let dropped = dropped.clone();
            spawn_without_signals(move || {
                let _done = done_tx;
                let result = open(&info).and_then(|out| write_log(out, &info, &incoming, &dropped));
                if let Err(e) = result {
                    // Not `eprintln!`, which panics if stderr is unwritable.
                    let _ = writeln!(io::stderr(), "parallax-layer: not recording: {e}");
                }
            })?
        };
        Ok(Recorder {
            frames,
            dropped,
            done: Mutex::new(done),
            thread,
        })
    }

    /// Queue a record without blocking, or count it as dropped.
    pub fn offer(&self, frame: Frame) {
        // Disconnected means the writer already failed and said so; there is no
        // longer a log for a count to go into.
        if let Err(TrySendError::Full(_)) = self.frames.try_send(frame) {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Write what is queued and the footer, waiting at most [`FINISH_TIMEOUT`].
    pub fn finish(self) {
        drop(self.frames);
        let done = self
            .done
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        if done.recv_timeout(FINISH_TIMEOUT) == Err(RecvTimeoutError::Disconnected) {
            let _ = self.thread.join();
        }
    }
}

/// Present-call timestamp: nanoseconds on CLOCK_MONOTONIC.
pub fn now_ns() -> u64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid out-pointer, and CLOCK_MONOTONIC always exists.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

fn create_log(dir: &Path, info: &DeviceInfo) -> io::Result<File> {
    let process: String = info
        .process
        .chars()
        .map(|c| match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '.' | '_' | '-' => c,
            _ => '_',
        })
        .collect();
    let mut n = 0;
    loop {
        let path = dir.join(format!("{process}-{}-{n}.jsonl", info.pid));
        match File::create_new(path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => n += 1,
            result => return result,
        }
    }
}

/// Spawn the writer with every signal blocked.
///
/// A process-directed signal goes to any thread that has it unblocked. Without
/// this, the application's handlers could run on our thread.
fn spawn_without_signals(body: impl FnOnce() + Send + 'static) -> io::Result<JoinHandle<()>> {
    // SAFETY: both sets are initialised by the calls that receive them, and the
    // new thread inherits the mask in force when it is created.
    unsafe {
        let mut all = std::mem::zeroed();
        let mut previous = std::mem::zeroed();
        libc::sigfillset(&mut all);
        libc::pthread_sigmask(libc::SIG_SETMASK, &all, &mut previous);
        let thread = std::thread::Builder::new()
            .name("parallax-log".into())
            .spawn(body);
        libc::pthread_sigmask(libc::SIG_SETMASK, &previous, std::ptr::null_mut());
        thread
    }
}

fn write_log(
    mut out: impl Write,
    info: &DeviceInfo,
    frames: &Receiver<Frame>,
    dropped: &AtomicU64,
) -> io::Result<()> {
    let mut buffer = Vec::new();
    push_line(
        &mut buffer,
        &Line::Header {
            version: FORMAT_VERSION,
            process: &info.process,
            pid: info.pid,
            device: &info.device,
            driver_version: info.driver_version,
        },
    )?;
    write_out(&mut out, &mut buffer)?;

    let mut last_write = Instant::now();
    loop {
        // With nothing buffered there is nothing to flush, so sleep until a
        // frame arrives instead of waking an idle application every second.
        let next = if buffer.is_empty() {
            frames.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            frames.recv_timeout(FLUSH_INTERVAL.saturating_sub(last_write.elapsed()))
        };
        match next {
            Ok(Frame { swapchain, t_ns }) => {
                if buffer.is_empty() {
                    last_write = Instant::now();
                }
                push_line(&mut buffer, &Line::Frame { swapchain, t_ns })?;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if last_write.elapsed() >= FLUSH_INTERVAL || buffer.len() >= FLUSH_BYTES {
            write_out(&mut out, &mut buffer)?;
        }
    }

    push_line(
        &mut buffer,
        &Line::End {
            dropped: dropped.load(Ordering::Relaxed),
        },
    )?;
    write_out(&mut out, &mut buffer)
}

fn push_line(buffer: &mut Vec<u8>, line: &Line) -> io::Result<()> {
    serde_json::to_writer(&mut *buffer, line)?;
    buffer.push(b'\n');
    Ok(())
}

fn write_out(out: &mut impl Write, buffer: &mut Vec<u8>) -> io::Result<()> {
    out.write_all(buffer)?;
    buffer.clear();
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Condvar;
    use std::time::{Duration, Instant};

    const FIXTURE: &str = include_str!("../../tests/data/layer-log-v1.jsonl");

    fn info() -> DeviceInfo {
        DeviceInfo {
            process: "vkcube".into(),
            pid: 4242,
            device: "Test GPU".into(),
            driver_version: 7,
        }
    }

    fn spawn_with(out: impl Write + Send + 'static, capacity: usize) -> io::Result<Recorder> {
        Recorder::spawn(move |_| Ok(out), capacity, info())
    }

    fn files(dir: &Path) -> Vec<PathBuf> {
        let mut found: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        found.sort();
        found
    }

    /// A writer that blocks until opened, standing in for a stalled disk.
    #[derive(Clone, Default)]
    struct Gate {
        open: Arc<(Mutex<bool>, Condvar)>,
        written: Arc<Mutex<Vec<u8>>>,
    }

    impl Gate {
        fn release(&self) {
            *self.open.0.lock().unwrap() = true;
            self.open.1.notify_all();
        }
    }

    impl Write for Gate {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let mut open = self.open.0.lock().unwrap();
            while !*open {
                open = self.open.1.wait(open).unwrap();
            }
            self.written.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn writes_v1_fixture() {
        let dir = tempfile::tempdir().unwrap();
        let recorder = Recorder::start(dir.path(), info()).unwrap();
        for t_ns in [1_000_000_000, 1_016_000_000] {
            recorder.offer(Frame {
                swapchain: 10,
                t_ns,
            });
        }
        recorder.finish();

        let files = files(dir.path());
        assert_eq!(files, [dir.path().join("vkcube-4242-0.jsonl")]);
        assert_eq!(std::fs::read_to_string(&files[0]).unwrap(), FIXTURE);
    }

    #[test]
    fn slow_writer_never_blocks_offer() {
        let gate = Gate::default();
        let recorder = spawn_with(gate.clone(), 4).unwrap();

        let started = Instant::now();
        for t_ns in 0..100 {
            recorder.offer(Frame { swapchain: 1, t_ns });
        }
        assert!(started.elapsed() < Duration::from_millis(100));

        gate.release();
        recorder.finish();
        let text = String::from_utf8(gate.written.lock().unwrap().clone()).unwrap();
        let written = text.matches("\"frame\"").count() as u64;
        let footer: serde_json::Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
        let dropped = footer["dropped"].as_u64().unwrap();
        assert!(dropped > 0, "{text}");
        assert_eq!(written + dropped, 100, "{text}");
    }

    #[test]
    fn finish_is_bounded() {
        let recorder = spawn_with(Gate::default(), 4).unwrap();
        let started = Instant::now();
        recorder.finish();
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    /// A log directory on a dead network mount.
    #[test]
    fn stalled_open_never_blocks_the_application() {
        let (_never, stall) = mpsc::channel::<()>();
        let started = Instant::now();
        let open = move |_: &DeviceInfo| {
            let _ = stall.recv();
            Ok(io::sink())
        };
        let recorder = Recorder::spawn(open, 4, info()).unwrap();
        for t_ns in 0..100 {
            recorder.offer(Frame { swapchain: 1, t_ns });
        }
        assert!(started.elapsed() < Duration::from_millis(100));
        recorder.finish();
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn write_error_disables_recording() {
        /// Accepts the header, then fails as a full disk would.
        struct Full {
            calls: Arc<Mutex<u32>>,
        }
        impl Write for Full {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                let mut calls = self.calls.lock().unwrap();
                *calls += 1;
                match *calls {
                    1 => Ok(buf.len()),
                    _ => Err(io::ErrorKind::StorageFull.into()),
                }
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let calls = Arc::new(Mutex::new(0));
        let writer = Full {
            calls: calls.clone(),
        };
        let recorder = spawn_with(writer, 4096).unwrap();
        recorder.offer(Frame {
            swapchain: 1,
            t_ns: 1,
        });
        // Outlast the flush interval, so the failure happens mid-run.
        std::thread::sleep(Duration::from_millis(1500));
        recorder.offer(Frame {
            swapchain: 1,
            t_ns: 2,
        });
        recorder.finish();
        // Header, then one failure. No retry and no footer.
        assert_eq!(*calls.lock().unwrap(), 2);
    }

    #[test]
    fn flushes_without_finish() {
        let dir = tempfile::tempdir().unwrap();
        let recorder = Recorder::start(dir.path(), info()).unwrap();
        recorder.offer(Frame {
            swapchain: 1,
            t_ns: 77,
        });
        let path = dir.path().join("vkcube-4242-0.jsonl");
        let deadline = Instant::now() + Duration::from_secs(2);
        while !std::fs::read_to_string(&path).is_ok_and(|text| text.contains("77")) {
            assert!(Instant::now() < deadline, "frame never reached the file");
            std::thread::sleep(Duration::from_millis(20));
        }
        recorder.finish();
    }

    #[test]
    fn existing_file_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let first = Recorder::start(dir.path(), info()).unwrap();
        let second = Recorder::start(dir.path(), info()).unwrap();
        first.finish();
        second.finish();
        assert_eq!(files(dir.path()).len(), 2);
    }

    #[test]
    fn process_name_is_sanitised() {
        let dir = tempfile::tempdir().unwrap();
        let mut info = info();
        info.process = "a/b c".into();
        Recorder::start(dir.path(), info).unwrap().finish();
        let files = files(dir.path());
        let name = files[0].file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("a_b_c-"), "{name}");
    }

    #[test]
    fn missing_directory_is_created() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("not/yet");
        Recorder::start(&nested, info()).unwrap().finish();
        assert_eq!(files(&nested).len(), 1);
    }

    /// The host application decides which threads handle its signals. Ours must
    /// never be picked, or its handlers would run on a thread it doesn't know.
    #[test]
    fn writer_thread_blocks_signals() {
        struct Spy(std::sync::mpsc::Sender<String>);
        impl Write for Spy {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                let _ = self
                    .0
                    .send(std::fs::read_to_string("/proc/thread-self/status")?);
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        fn blocks_sigterm(status: &str) -> bool {
            let mask = status
                .lines()
                .find_map(|l| l.strip_prefix("SigBlk:"))
                .unwrap();
            let mask = u64::from_str_radix(mask.trim(), 16).unwrap();
            mask & (1 << (libc::SIGTERM - 1)) != 0
        }

        let (tx, rx) = std::sync::mpsc::channel();
        let recorder = spawn_with(Spy(tx), 4).unwrap();
        assert!(blocks_sigterm(
            &rx.recv_timeout(Duration::from_secs(2)).unwrap()
        ));
        recorder.finish();
        // ...and the application's own mask is left as it was.
        let own = std::fs::read_to_string("/proc/thread-self/status").unwrap();
        assert!(!blocks_sigterm(&own));
    }
}
