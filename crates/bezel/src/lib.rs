//! Bezel frames and their sidecars, read the same way by the player
//! (`crates/play`) and by `remodel bezel check`: the picture decoder and its
//! limits (`art`), the frame file and the window found in it (`frame`), the
//! sidecar's keys (`sidecar`), the RetroArch overlay converter (`import`), the layers, lamps and binds it declares
//! (`spec`), the file-name rules (`names`) and the report (`check`).
//! Docs: docs/bezels-reference.md.

pub mod art;
pub mod check;
mod exif;
pub mod follow;
pub mod frame;
pub mod import;
pub mod layout;
pub mod names;
pub mod sidecar;
pub mod spec;
