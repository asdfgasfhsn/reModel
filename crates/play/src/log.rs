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
//! (a front end's pipe, no console). The copy on to the original goes
//! through a bounded queue to a thread of its own (`Forward`), so a
//! terminal or front end that stops reading loses lines from its copy
//! (noted once in the file) but never holds up the player: before, a
//! print waited once the pipe was full, and the player stopped there.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};

static FILE: OnceLock<Mutex<File>> = OnceLock::new();
static BEGAN: OnceLock<Instant> = OnceLock::new();
/// Why the session is ending, the first reason given (`reason`).
static REASON: Mutex<Option<&'static str>> = Mutex::new(None);
/// The log's path, for the crash handler (which must not wait on `FILE`).
static PATH: OnceLock<PathBuf> = OnceLock::new();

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
    let _ = PATH.set(path.clone());
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        // (The wheel first: collecting a backtrace takes a while.)
        let bt = stopped_first(crate::wheel_force::stop_all, std::backtrace::Backtrace::force_capture);
        write_file(format!("panic         thread '{}': {info}\n{bt}\n", thread.name().unwrap_or("unnamed")).as_bytes());
        default(info);
    }));
    tee::start();
    #[cfg(windows)]
    crash::install();
    Some(path)
}

/// `stop`, then `slow`.
fn stopped_first<T>(stop: impl FnOnce(), slow: impl FnOnce() -> T) -> T {
    stop();
    slow()
}

/// Note a startup step in the log before it starts ("graphics device
/// (..., Dx12 backend)"), so a log that ends there says where the player
/// died. Written to the file at once, not through the stdout pipe, whose
/// last lines a hard crash can lose.
pub fn step(what: &str) {
    note(&format!("starting      {what}"));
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

/// Chunks the copy to the original stream may fall behind by before it
/// loses some (8 KB reads: up to 2 MB).
#[cfg(any(unix, windows))]
const FORWARD_QUEUE: usize = 256;

/// A stream's copy to where it was going (the terminal, a front end's
/// pipe): written on a thread of its own from a bounded queue, so the
/// reader, and through it every print in the player, never waits on it.
#[cfg(any(unix, windows))]
struct Forward {
    tx: Option<mpsc::SyncSender<Vec<u8>>>,
    done: mpsc::Receiver<()>,
    dropping: bool,
}

#[cfg(any(unix, windows))]
impl Forward {
    /// Start the copy: `write` takes each chunk and says whether to go on
    /// (false: the original is closed or broken, the rest is dropped).
    fn spawn(
        name: &str,
        slot: &'static crate::watch::Slot,
        mut write: impl FnMut(&[u8]) -> bool + Send + 'static,
    ) -> Option<Forward> {
        let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(FORWARD_QUEUE);
        let (done_tx, done) = mpsc::channel();
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let mut on = true;
                for chunk in rx {
                    if on {
                        // Not a hang of the player's: its prints go on.
                        crate::watch::idle!(slot, "writing to the terminal or front end the player was started with");
                        on = write(&chunk);
                    }
                    crate::watch::idle!(slot, "waiting for output");
                }
                let _ = done_tx.send(());
            })
            .ok()?;
        Some(Forward { tx: Some(tx), done, dropping: false })
    }

    /// Queue `chunk` for the copy, or drop it if the copy is that far
    /// behind (said once in the file each time it starts dropping).
    fn send(&mut self, chunk: &[u8]) {
        let Some(tx) = &self.tx else { return };
        match tx.try_send(chunk.to_vec()) {
            Ok(()) => self.dropping = false,
            Err(mpsc::TrySendError::Full(_)) => {
                if !self.dropping {
                    self.dropping = true;
                    write_file(
                        b"log           the terminal or front end stopped reading: its copy loses lines until it reads again (this file has them all)\n",
                    );
                }
            }
            Err(mpsc::TrySendError::Disconnected(_)) => self.tx = None,
        }
    }

    /// The stream ended: let the copy finish, waiting two seconds at most
    /// (a stalled front end must not keep the player alive).
    fn close(mut self) {
        self.tx = None;
        let _ = self.done.recv_timeout(Duration::from_secs(2));
    }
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
                        let name = if fd == 1 { "log stdout copy" } else { "log stderr copy" };
                        let mut fwd = super::Forward::spawn(name, slot, move |b| out.write_all(b).is_ok());
                        let mut buf = [0u8; 8192];
                        while let Ok(n) = reader.read(&mut buf) {
                            if n == 0 {
                                break;
                            }
                            super::write_file(&buf[..n]);
                            if let Some(f) = &mut fwd {
                                f.send(&buf[..n]);
                            }
                        }
                        if let Some(f) = fwd {
                            f.close();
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

    /// Pipe capacity: room for a burst of output while the reader writes
    /// the file.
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
        let forward = !orig.is_null() && orig != INVALID_HANDLE_VALUE;
        let mut fwd = if forward {
            let orig_u = orig as usize;
            let name = if std::ptr::eq(slot, &watch::OUT) { "log stdout copy" } else { "log stderr copy" };
            super::Forward::spawn(name, slot, move |chunk| write_orig(orig_u as HANDLE, chunk))
        } else {
            None
        };
        let mut buf = [0u8; 8192];
        loop {
            let mut n = 0u32;
            // SAFETY: `buf` is valid for its length.
            let ok = unsafe { ReadFile(read, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n, null_mut()) };
            if ok == 0 || n == 0 {
                break;
            }
            let chunk = &buf[..n as usize];
            super::write_file(chunk);
            if let Some(f) = &mut fwd {
                f.send(chunk);
            }
        }
        if let Some(f) = fwd {
            f.close();
        }
        // SAFETY: the read end is ours.
        unsafe { CloseHandle(read) };
    }

    /// A writer for the original handle `orig`, for `Forward`: a console
    /// takes UTF-16 (a character cut by a chunk's end waits for the next),
    /// a pipe or file the bytes. False once it fails: closed or broken.
    fn write_orig(orig: HANDLE, chunk: &[u8]) -> bool {
        thread_local! {
            static CARRY: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        let mut mode = 0u32;
        // SAFETY: a handle call on a handle the caller checked.
        let console = unsafe { GetConsoleMode(orig, &mut mode) } != 0;
        if console {
            return CARRY.with_borrow_mut(|carry| {
                carry.extend_from_slice(chunk);
                let keep = match std::str::from_utf8(carry) {
                    Err(e) if e.error_len().is_none() => carry.len() - e.valid_up_to(),
                    _ => 0,
                };
                let take = carry.len() - keep;
                let text = String::from_utf8_lossy(&carry[..take]).into_owned();
                carry.drain(..take);
                let wide: Vec<u16> = text.encode_utf16().collect();
                let mut done = 0u32;
                // SAFETY: `wide` is valid for its length.
                unsafe { WriteConsoleW(orig, wide.as_ptr().cast(), wide.len() as u32, &mut done, null()) != 0 }
            });
        }
        let mut left = chunk;
        while !left.is_empty() {
            let mut done = 0u32;
            // SAFETY: `left` is valid for its length.
            let ok = unsafe { WriteFile(orig, left.as_ptr().cast(), left.len() as u32, &mut done, null_mut()) };
            if ok == 0 || done == 0 {
                return false;
            }
            left = &left[done as usize..];
        }
        true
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

/// A hard crash on Windows (an access violation in the player or a graphics
/// driver, a stack overflow, an illegal instruction) kills the process
/// without a panic. The filter writes the exception's code, address and
/// module, the faulting thread's name and a backtrace to the log, and a
/// minidump (`crash.dmp`) beside it, then lets Windows end the process as
/// it would have. It takes no lock the crashed thread might hold.
#[cfg(windows)]
mod crash {
    use std::io::Write;
    use windows_sys::Win32::Foundation::{EXCEPTION_ACCESS_VIOLATION, EXCEPTION_IN_PAGE_ERROR};
    use windows_sys::Win32::System::Diagnostics::Debug::{
        SetUnhandledExceptionFilter, EXCEPTION_POINTERS, MINIDUMP_EXCEPTION_INFORMATION,
    };
    use windows_sys::Win32::System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
        GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    };

    const EXCEPTION_CONTINUE_SEARCH: i32 = 0;

    pub fn install() {
        // SAFETY: registers a callback with the right signature.
        unsafe { SetUnhandledExceptionFilter(Some(filter)) };
    }

    /// The file name of the module holding `addr` (a driver's DLL, say).
    fn module_of(addr: usize) -> String {
        let mut module = std::ptr::null_mut();
        // SAFETY: with FROM_ADDRESS the "name" is the address itself.
        let ok = unsafe {
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                addr as *const u16,
                &mut module,
            )
        };
        if ok == 0 {
            return "no module".into();
        }
        let mut buf = [0u16; 520];
        // SAFETY: `buf` is valid for its length.
        let n = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) } as usize;
        let path = String::from_utf16_lossy(&buf[..n.min(buf.len())]);
        let base = module as usize;
        format!("{} + {:#x}", path.rsplit('\\').next().unwrap_or(&path), addr.wrapping_sub(base))
    }

    unsafe extern "system" fn filter(info: *const EXCEPTION_POINTERS) -> i32 {
        // SAFETY: Windows passes a valid record for the call.
        let rec = unsafe { &*(*info).ExceptionRecord };
        let addr = rec.ExceptionAddress as usize;
        let mut what = format!("exception {:#010x} at {addr:#x} ({})", rec.ExceptionCode as u32, module_of(addr));
        if (rec.ExceptionCode == EXCEPTION_ACCESS_VIOLATION || rec.ExceptionCode == EXCEPTION_IN_PAGE_ERROR)
            && rec.NumberParameters >= 2
        {
            let kind = match rec.ExceptionInformation[0] {
                0 => "reading",
                1 => "writing",
                _ => "executing",
            };
            what += &format!(", {kind} {:#x}", rec.ExceptionInformation[1]);
        }
        let thread = std::thread::current();
        let bt = std::backtrace::Backtrace::force_capture();
        let text = format!(
            "crash         thread '{}': {what}\n{bt}\nthe player is ending; crash.dmp beside this log has every thread\n",
            thread.name().unwrap_or("unnamed")
        );
        // The log's own lock may be held by the crashed thread: take it if
        // free, else append through a handle of our own.
        let wrote = super::FILE.get().is_some_and(|f| match f.try_lock() {
            Ok(mut f) => f.write_all(text.as_bytes()).and_then(|_| f.flush()).is_ok(),
            Err(_) => false,
        });
        if !wrote {
            if let Some(p) = super::PATH.get() {
                if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(p) {
                    let _ = f.write_all(text.as_bytes());
                }
            }
        }
        if let Some(p) = super::PATH.get() {
            let _ = write_dump(&p.with_file_name("crash.dmp"), info);
        }
        EXCEPTION_CONTINUE_SEARCH
    }

    fn write_dump(path: &std::path::Path, info: *const EXCEPTION_POINTERS) -> Result<(), ()> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Diagnostics::Debug::{
            MiniDumpNormal, MiniDumpWithThreadInfo, MiniDumpWriteDump,
        };
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId};
        let file = std::fs::File::create(path).map_err(|_| ())?;
        let ex = MINIDUMP_EXCEPTION_INFORMATION {
            // SAFETY: a plain query.
            ThreadId: unsafe { GetCurrentThreadId() },
            ExceptionPointers: info.cast_mut(),
            ClientPointers: 0,
        };
        // SAFETY: valid handle and exception record for the call.
        let ok = unsafe {
            MiniDumpWriteDump(
                GetCurrentProcess(),
                GetCurrentProcessId(),
                file.as_raw_handle() as _,
                MiniDumpNormal | MiniDumpWithThreadInfo,
                &ex,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        if ok == 0 {
            Err(())
        } else {
            Ok(())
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

/// The operating system's name and version and the kernel's, for a report
/// (no host or user names; nothing is run: files and system calls only).
pub fn os_details() -> String {
    #[cfg(target_os = "linux")]
    {
        let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
        let name = read("/etc/os-release")
            .lines()
            .find_map(|l| l.strip_prefix("PRETTY_NAME="))
            .map(|v| v.trim_matches('"').to_string())
            .unwrap_or_else(|| "Linux".into());
        return format!("{name}, kernel {}", read("/proc/sys/kernel/osrelease").trim());
    }
    #[cfg(target_os = "macos")]
    // SAFETY: sysctlbyname with a buffer and its length.
    unsafe {
        let mut buf = [0u8; 64];
        let mut len = buf.len();
        let name = c"kern.osrelease";
        if libc::sysctlbyname(name.as_ptr(), buf.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) == 0 {
            let s = String::from_utf8_lossy(&buf[..len]);
            let mut pv = [0u8; 32];
            let mut plen = pv.len();
            let pname = c"kern.osproductversion";
            let product = if libc::sysctlbyname(
                pname.as_ptr(),
                pv.as_mut_ptr().cast(),
                &mut plen,
                std::ptr::null_mut(),
                0,
            ) == 0
            {
                format!(" {}", String::from_utf8_lossy(&pv[..plen]).trim_end_matches('\0').trim())
            } else {
                String::new()
            };
            return format!("macOS{product}, Darwin kernel {}", s.trim_end_matches('\0').trim());
        }
    }
    #[cfg(windows)]
    // SAFETY: RtlGetVersion fills a struct whose size is set first.
    unsafe {
        use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
        use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
        let mut v: OSVERSIONINFOW = std::mem::zeroed();
        v.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as u32;
        if RtlGetVersion(&mut v) == 0 {
            // 10.0 is both; Windows 11 starts at build 22000.
            let name = if v.dwMajorVersion == 10 && v.dwBuildNumber >= 22000 {
                "Windows 11".to_string()
            } else {
                format!("Windows {}.{}", v.dwMajorVersion, v.dwMinorVersion)
            };
            return format!("{name}, build {}", v.dwBuildNumber);
        }
    }
    #[allow(unreachable_code)]
    std::env::consts::OS.to_string()
}

/// Physical cores (Linux: distinct package and core ids in /proc/cpuinfo;
/// elsewhere unknown).
pub fn physical_cores() -> Option<usize> {
    #[cfg(target_os = "linux")]
    {
        let t = std::fs::read_to_string("/proc/cpuinfo").ok()?;
        let (mut set, mut phys, mut core) = (std::collections::HashSet::new(), None, None);
        for l in t.lines().chain(std::iter::once("")) {
            if l.is_empty() {
                if let (Some(p), Some(c)) = (phys.take(), core.take()) {
                    set.insert((p, c));
                }
            } else if let Some((k, v)) = l.split_once(':') {
                match k.trim() {
                    "physical id" => phys = Some(v.trim().to_string()),
                    "core id" => core = Some(v.trim().to_string()),
                    _ => {}
                }
            }
        }
        return (!set.is_empty()).then_some(set.len());
    }
    #[allow(unreachable_code)]
    None
}

pub fn cpu_name() -> String {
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

#[cfg(all(test, any(unix, windows)))]
mod tests {
    use super::*;

    /// A terminal or front end that never reads holds up neither the
    /// stream's reader nor the end of the session.
    #[test]
    fn a_stalled_copy_never_blocks_the_reader() {
        let (stall_tx, stall) = mpsc::channel::<()>();
        let mut fwd = Forward::spawn("test copy", &crate::watch::OUT, move |_| {
            // Blocks until the test ends: a pipe nobody reads.
            let _ = stall.recv();
            true
        })
        .unwrap();
        let t = Instant::now();
        for _ in 0..FORWARD_QUEUE * 4 {
            fwd.send(&[0u8; 8192]);
        }
        assert!(fwd.dropping, "past the queue's room, chunks are dropped");
        assert!(t.elapsed() < Duration::from_secs(1), "sending never waited: {:?}", t.elapsed());
        let t = Instant::now();
        fwd.close();
        let waited = t.elapsed();
        assert!(
            waited >= Duration::from_millis(1900) && waited < Duration::from_secs(3),
            "close waits 2 s at most: {waited:?}"
        );
        drop(stall_tx);
    }
}

#[cfg(test)]
mod panic_hook_tests {
    #[test]
    fn the_wheel_is_stopped_before_the_backtrace() {
        let order = std::cell::RefCell::new(Vec::new());
        super::stopped_first(|| order.borrow_mut().push("stop"), || order.borrow_mut().push("trace"));
        assert_eq!(*order.borrow(), ["stop", "trace"]);
    }
}
