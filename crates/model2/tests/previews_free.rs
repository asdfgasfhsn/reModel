//! A launcher preview is a machine made, run for a little and dropped, over
//! and over. What one took from the heap is given back with it.

use std::alloc::{GlobalAlloc, Layout, System};
use std::path::Path;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

static LIVE: AtomicIsize = AtomicIsize::new(0);

struct Counting;

// SAFETY: every call goes to `System`; only sizes are counted.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size() as isize, Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as isize, Relaxed);
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// What a preview holds, made and dropped. (One test in this file: the
/// count is the whole process's.)
#[test]
fn a_dropped_preview_gives_back_what_it_took() {
    std::env::set_var("REMODEL_ROM_CACHE", "off");
    let rom = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom");
    let game = romset::games::find("daytona").expect("the manifest");
    if romset::RomSet::load(game, &rom, false).is_err() {
        eprintln!("skipped: no {} in rom/", game.id);
        return;
    }
    let preview = || {
        let roms = romset::RomSet::load(game, &rom, false).expect("loaded once already");
        let mut machine = model2::Machine::new(&roms);
        machine.enable_jit(model2::jit::Config::default()).expect("the JIT");
        while machine.frames < 30 {
            machine.run_slice(u64::MAX).expect("the game runs");
        }
        drop(model2::audio::Live::new(&roms));
        drop(machine);
        // (The translation workers may still hold a block.)
        let asked = Instant::now();
        while model2::jit::busy() > 0 && asked.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    // What is made once (tables, the workers, their compilers) first.
    preview();
    preview();
    let before = LIVE.load(Relaxed);
    for _ in 0..6 {
        preview();
    }
    let grown = LIVE.load(Relaxed) - before;
    assert!(grown < 16 << 20, "six previews left {} KiB behind", grown >> 10);
}
