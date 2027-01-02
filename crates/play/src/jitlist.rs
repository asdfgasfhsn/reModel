//! A set's JIT hot-block list (docs/jit.md, "Hot-block list"): the
//! translated blocks' starts, kept between sessions (`jit_list_path`) so
//! the workers translate them ahead of the game. One for both boards:
//! Model 2's i960 and copro JITs, Model 3's PowerPC JIT. Saved when it
//! grew: on leaving the game and every half a minute.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) struct JitList {
    path: PathBuf,
    list: Arc<model2::jit::HotList>,
    saved: Instant,
}

impl JitList {
    /// `set`'s list, as last kept (empty if none).
    pub(crate) fn open(set: &str) -> JitList {
        let path = crate::jit_list_path(set);
        let list = Arc::new(model2::jit::HotList::load(&path));
        JitList { path, list, saved: Instant::now() }
    }

    /// The list, to give a machine's JIT.
    pub(crate) fn list(&self) -> &Arc<model2::jit::HotList> {
        &self.list
    }

    /// Where it is kept.
    pub(crate) fn path(&self) -> &PathBuf {
        &self.path
    }

    /// Write it if it grew.
    pub(crate) fn save(&mut self) {
        self.saved = Instant::now();
        if let Err(e) = self.list.save(&self.path) {
            eprintln!("{}: can't keep the JIT's hot-block list: {e}", self.path.display());
        }
    }

    /// Write it if it grew and half a minute has gone since it was last.
    pub(crate) fn now_and_then(&mut self) {
        if self.saved.elapsed() > Duration::from_secs(30) {
            self.save();
        }
    }
}
