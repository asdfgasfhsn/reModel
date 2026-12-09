//! The session log (docs/play.md, "Files"): everything the player prints,
//! on the terminal as before and also into `<data>/play.log` (the session
//! before kept as `play.prev.log`), so a run started from a desktop
//! launcher or a front end, without a terminal, still leaves something to
//! report. A panic is written there with its backtrace before anything
//! else happens, the hang watchdog's lines too (`watch`), and `exit` ends
//! a session that stopped cleanly (so a log without one is a crash or a
//! kill).
//!
//! The process's stdout and stderr are pipes read by a thread each, which
//! writes what comes to the file and then on to where it was going: on
//! Unix by replacing descriptors 1 and 2, on Windows by replacing the
//! standard handles (Rust looks them up at every write). Every line, the
//! libraries' too, reaches the file even when nothing reads the original
//! (a front end's pipe, no console). The file is written first, so a
//! front end that stops reading its pipe stops the terminal copy (and
//! the player, at its next print, once the pipe is full: `watch` names
//! the thread) but not the file.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

static FILE: OnceLock<Mutex<File>> = OnceLock::new();
static BEGAN: OnceLock<Instant> = OnceLock::new();
/// Why the session is ending, the first reason given (`reason`).
static REASON: Mutex<Option<&'static str>> = Mutex::new(None);

/// Start the log in `dir` (the player's data folder): keep the last one as
/// `play.prev.log`, open `play.log`, copy stdout and stderr into it, and
/// write panics to it. Returns the log's path, or None if it can't be made
/// (the player carries on without one).
pub fn start(dir: &Path) -> Option<PathBuf> {
    let _ = BEGAN.set(Instant::now());
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("play.log");
    let _ = std::fs::rename(&path, dir.join("play.prev.log"));
    let file = File::create(&path).ok()?;
    let _ = FILE.set(Mutex::new(file));
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let bt = std::backtrace::Backtrace::force_capture();
        write_file(format!("panic         thread '{}': {info}\n{bt}\n", thread.name().unwrap_or("unnamed")).as_bytes());
        default(info);
    }));
    tee::start();
    Some(path)
}

/// Write `bytes` to the file only (not the terminal).
fn write_file(bytes: &[u8]) {
    if let Some(f) = FILE.get() {
        if let Ok(mut f) = f.lock() {
            let _ = f.write_all(bytes);
            let _ = f.flush();
        }
    }
}

/// A line for the log from a thread that must not wait on the terminal
/// (the watchdog's): the file only, or without a file the terminal, from
/// a thread of its own.
pub fn note(line: &str) {
    if FILE.get().is_some() {
        write_file(format!("{line}\n").as_bytes());
    } else {
        let line = line.to_string();
        let _ = std::thread::Builder::new().name("log note".into()).spawn(move || eprintln!("{line}"));
    }
}

/// Say why the session is ending ("window closed", "quit", "--seconds");
/// the first reason given is the one `finish` logs.
pub fn reason(why: &'static str) {
    let mut r = REASON.lock().unwrap_or_else(|e| e.into_inner());
    r.get_or_insert(why);
}

/// Before the process exits: log `exit`, and let what was printed reach
/// the file.
pub fn finish() {
    let why = REASON.lock().unwrap_or_else(|e| e.into_inner()).unwrap_or("ended");
    let secs = BEGAN.get().map_or(0.0, |t| t.elapsed().as_secs_f64());
    println!("exit          {why}; ran {secs:.1} s");
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    tee::finish();
}

#[cfg(not(any(unix, windows)))]
mod tee {
    pub fn start() {}
    pub fn finish() {}
}

#[cfg(unix)]
mod tee {
    use crate::watch;
    use std::io::{Read, Write};
    use std::os::fd::FromRawFd;
    use std::sync::Mutex;
    use std::thread::JoinHandle;

    /// Each copied stream: its original descriptor and the reader thread.
    static STREAMS: Mutex<Vec<(i32, i32, JoinHandle<()>)>> = Mutex::new(Vec::new());

    pub fn start() {
        for fd in [1, 2] {
            // SAFETY: plain descriptor calls; on any failure the stream is
            // left as it was.
            unsafe {
                let orig = libc::dup(fd);
                if orig < 0 {
                    continue;
                }
                let mut p = [0; 2];
                if libc::pipe(p.as_mut_ptr()) != 0 {
                    libc::close(orig);
                    continue;
                }
                let (r, w) = (p[0], p[1]);
                if libc::dup2(w, fd) < 0 {
                    libc::close(r);
                    libc::close(w);
                    libc::close(orig);
                    continue;
                }
                libc::close(w);
                let mut reader = std::fs::File::from_raw_fd(r);
                let out_fd = libc::dup(orig);
                let mut out = std::fs::File::from_raw_fd(out_fd);
                let h = std::thread::Builder::new()
                    .name(if fd == 1 { "log stdout" } else { "log stderr" }.into())
                    .spawn(move || {
                        let slot = if fd == 1 { &watch::OUT } else { &watch::ERR };
                        let mut buf = [0u8; 8192];
                        while let Ok(n) = reader.read(&mut buf) {
                            if n == 0 {
                                break;
                            }
                            super::write_file(&buf[..n]);
                            watch::run!(slot, "writing to the terminal or pipe the player was started with");
                            let _ = out.write_all(&buf[..n]);
                            watch::idle!(slot, "waiting for output");
                        }
                    });
                match h {
                    Ok(h) => STREAMS.lock().unwrap().push((fd, orig, h)),
                    Err(_) => {
                        libc::dup2(orig, fd);
                        libc::close(orig);
                    }
                }
            }
        }
    }

    /// Put the original descriptors back, which closes the pipes, and wait
    /// for the readers to write what was left in them.
    pub fn finish() {
        let streams = std::mem::take(&mut *STREAMS.lock().unwrap());
        for (fd, orig, h) in streams {
            // SAFETY: as in `start`.
            unsafe {
                libc::dup2(orig, fd);
                libc::close(orig);
            }
            let _ = h.join();
        }
    }
}

#[cfg(windows)]
mod tee {
    use crate::watch;
    use std::ptr::{null, null_mut};
    use std::sync::{mpsc, Mutex};
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{ReadFile, WriteFile};
    use windows_sys::Win32::System::Console::{
        GetConsoleMode, GetStdHandle, SetStdHandle, WriteConsoleW, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE,
    };
    use windows_sys::Win32::System::Pipes::CreatePipe;

    /// A replaced standard handle: its id, the original, the pipe's write
    /// end, and the reader thread's "done" signal.
    struct Stream {
        id: u32,
        orig: usize,
        write: usize,
        done: mpsc::Receiver<()>,
    }

    static STREAMS: Mutex<Vec<Stream>> = Mutex::new(Vec::new());

    /// Pipe capacity: a stalled terminal costs the player nothing until
    /// this much has been printed.
    const PIPE: u32 = 256 * 1024;

    pub fn start() {
        for (id, slot) in [(STD_OUTPUT_HANDLE, &watch::OUT), (STD_ERROR_HANDLE, &watch::ERR)] {
            // SAFETY: plain handle calls; on any failure the standard
            // handle is left as it was.
            unsafe {
                let orig = GetStdHandle(id);
                let (mut r, mut w): (HANDLE, HANDLE) = (null_mut(), null_mut());
                if CreatePipe(&mut r, &mut w, null(), PIPE) == 0 {
                    continue;
                }
                if SetStdHandle(id, w) == 0 {
                    CloseHandle(r);
                    CloseHandle(w);
                    continue;
                }
                let (read, orig_u) = (r as usize, orig as usize);
                let (tx, done) = mpsc::channel();
                let spawned = std::thread::Builder::new()
                    .name(if id == STD_OUTPUT_HANDLE { "log stdout" } else { "log stderr" }.into())
                    .spawn(move || {
                        pump(read as HANDLE, orig_u as HANDLE, slot);
                        let _ = tx.send(());
                    });
                match spawned {
                    Ok(_) => STREAMS.lock().unwrap().push(Stream { id, orig: orig_u, write: w as usize, done }),
                    Err(_) => {
                        SetStdHandle(id, orig);
                        CloseHandle(r);
                        CloseHandle(w);
                    }
                }
            }
        }
    }

    /// Read the pipe until it closes: each chunk to the file, then to the
    /// original handle if there is a usable one (none for a start with no
    /// console, or a front end that gave no handle; a console takes
    /// UTF-16, a pipe or file the bytes). The pipe's read end is owned
    /// here; `orig` is a standard handle that outlives the thread, or
    /// null or invalid.
    fn pump(read: HANDLE, orig: HANDLE, slot: &'static watch::Slot) {
        let mut forward = !orig.is_null() && orig != INVALID_HANDLE_VALUE;
        let mut mode = 0u32;
        // SAFETY: a handle call on a handle checked above.
        let console = forward && unsafe { GetConsoleMode(orig, &mut mode) } != 0;
        let mut buf = [0u8; 8192];
        let mut carry: Vec<u8> = Vec::new();
        loop {
            let mut n = 0u32;
            // SAFETY: `buf` is valid for its length.
            let ok = unsafe { ReadFile(read, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n, null_mut()) };
            if ok == 0 || n == 0 {
                break;
            }
            let chunk = &buf[..n as usize];
            super::write_file(chunk);
            if !forward {
                continue;
            }
            watch::run!(slot, "writing to the console or pipe the player was started with");
            if console {
                carry.extend_from_slice(chunk);
                let keep = match std::str::from_utf8(&carry) {
                    // A character cut by the chunk's end waits for the next.
                    Err(e) if e.error_len().is_none() => carry.len() - e.valid_up_to(),
                    _ => 0,
                };
                let take = carry.len() - keep;
                let text = String::from_utf8_lossy(&carry[..take]).into_owned();
                carry.drain(..take);
                let wide: Vec<u16> = text.encode_utf16().collect();
                let mut done = 0u32;
                // SAFETY: `wide` is valid for its length.
                if unsafe { WriteConsoleW(orig, wide.as_ptr().cast(), wide.len() as u32, &mut done, null()) } == 0 {
                    forward = false;
                }
            } else {
                let mut left = chunk;
                while !left.is_empty() {
                    let mut done = 0u32;
                    // SAFETY: `left` is valid for its length.
                    let ok = unsafe { WriteFile(orig, left.as_ptr().cast(), left.len() as u32, &mut done, null_mut()) };
                    if ok == 0 || done == 0 {
                        // Closed or broken: the file goes on alone.
                        forward = false;
                        break;
                    }
                    left = &left[done as usize..];
                }
            }
            watch::idle!(slot, "waiting for output");
        }
        // SAFETY: the read end is ours.
        unsafe { CloseHandle(read) };
    }

    /// Put the original handles back, close the pipes, and wait (two
    /// seconds at most: a stalled front end must not keep the player
    /// alive) for the readers to write what was left in them.
    pub fn finish() {
        let streams = std::mem::take(&mut *STREAMS.lock().unwrap());
        for s in streams {
            // SAFETY: as in `start`.
            unsafe {
                SetStdHandle(s.id, s.orig as HANDLE);
                CloseHandle(s.write as HANDLE);
            }
            let _ = s.done.recv_timeout(Duration::from_secs(2));
        }
    }
}

/// Write a minidump of this process (every thread's stack, the modules)
/// to `path`; its size in bytes. For `watch`'s first hang.
#[cfg(windows)]
pub fn write_minidump(path: &Path) -> Result<u64, String> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Diagnostics::Debug::{MiniDumpNormal, MiniDumpWithThreadInfo, MiniDumpWriteDump};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId};
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    // SAFETY: the file handle is valid for the call; no callbacks or extra streams.
    let ok = unsafe {
        MiniDumpWriteDump(
            GetCurrentProcess(),
            GetCurrentProcessId(),
            file.as_raw_handle() as _,
            MiniDumpNormal | MiniDumpWithThreadInfo,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if ok == 0 {
        return Err(format!("MiniDumpWriteDump failed: {}", std::io::Error::last_os_error()));
    }
    Ok(file.metadata().map_or(0, |m| m.len()))
}

/// The host, for the start of the log: OS and architecture, the CPU's
/// name, its threads.
pub fn host() -> String {
    let threads = std::thread::available_parallelism().map_or(0, |n| n.get());
    format!("{} {}, {}, {threads} threads", std::env::consts::OS, std::env::consts::ARCH, cpu_name())
}

fn cpu_name() -> String {
    #[cfg(target_os = "linux")]
    if let Ok(t) = std::fs::read_to_string("/proc/cpuinfo") {
        if let Some(l) = t.lines().find(|l| l.starts_with("model name")) {
            return l.split_once(':').map_or("", |(_, v)| v).trim().to_string();
        }
    }
    #[cfg(target_os = "macos")]
    // SAFETY: sysctlbyname with a buffer and its length.
    unsafe {
        let mut buf = [0u8; 128];
        let mut len = buf.len();
        let name = c"machdep.cpu.brand_string";
        if libc::sysctlbyname(name.as_ptr(), buf.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) == 0 {
            let s = String::from_utf8_lossy(&buf[..len]);
            return s.trim_end_matches('\0').trim().to_string();
        }
    }
    #[cfg(windows)]
    if let Ok(s) = std::env::var("PROCESSOR_IDENTIFIER") {
        return s;
    }
    "an unknown CPU".into()
}
