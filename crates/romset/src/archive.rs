//! A ROM set's archive, whatever its format: a zip ([`crate::zip`]) or, on
//! native targets, a 7z ([`crate::sevenz`]). Both list their members from the
//! archive's directory alone (name, size, CRC-32) and read one on request, so
//! the locator and the set loader treat them alike.

use std::path::Path;

use crate::zip::{Member, Zip};

/// Archive extensions a ROM folder is searched for, in order of preference
/// (a set with both a zip and a 7z is read from the zip).
#[cfg(not(target_arch = "wasm32"))]
pub const EXTENSIONS: &[&str] = &["zip", "7z"];
#[cfg(target_arch = "wasm32")]
pub const EXTENSIONS: &[&str] = &["zip"];

/// Where set `set`'s archive is in ROM folder `dir`: `<set>.zip`, else `<set>.7z` (the
/// order of [`EXTENSIONS`]). Every board's set search goes through this (a Model 2 set's
/// chips, `Places::open`; a Model 3 set's, `model3::rom::find`, which asks it of each of its
/// folders), so both find the same files.
pub fn find(dir: &Path, set: &str) -> Option<std::path::PathBuf> {
    EXTENSIONS.iter().map(|ext| dir.join(format!("{set}.{ext}"))).find(|p| p.is_file())
}

pub enum Archive {
    Zip(Zip),
    #[cfg(not(target_arch = "wasm32"))]
    SevenZ(Box<crate::sevenz::SevenZ>),
}

/// Which stored name `name` means: a name with a folder (`topskatrj/epr-19753.15`)
/// matches the stored path (or its tail); a bare name matches a member at the top
/// of the archive, else the first one of that name in any folder. Case-insensitive.
pub(crate) fn pick_name<'a>(names: impl Iterator<Item = &'a str> + Clone, name: &str) -> Option<usize> {
    let want = name.to_ascii_lowercase();
    if want.contains('/') {
        let tail = format!("/{want}");
        return names.clone().position(|n| {
            let n = n.to_ascii_lowercase();
            n == want || n.ends_with(&tail)
        });
    }
    let base = |n: &str| n.rsplit('/').next().unwrap_or(n).to_ascii_lowercase();
    names.clone().position(|n| n.to_ascii_lowercase() == want).or_else(|| names.clone().position(|n| base(n) == want))
}

impl Archive {
    /// Open the archive at `path` by its extension (`.7z`, else a zip): only its directory is read.
    pub fn open(path: &Path) -> Result<Archive, String> {
        #[cfg(not(target_arch = "wasm32"))]
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("7z")) {
            return crate::sevenz::SevenZ::open(path).map(|s| Archive::SevenZ(Box::new(s)));
        }
        Zip::open(path).map(Archive::Zip)
    }

    /// The archive's file, if it came from one.
    pub fn path(&self) -> Option<&Path> {
        match self {
            Archive::Zip(z) => z.path(),
            #[cfg(not(target_arch = "wasm32"))]
            Archive::SevenZ(s) => Some(s.path()),
        }
    }

    /// The file's size and modification time as text: changes when the file does.
    pub fn stamp(&self) -> &str {
        match self {
            Archive::Zip(z) => z.stamp(),
            #[cfg(not(target_arch = "wasm32"))]
            Archive::SevenZ(s) => s.stamp(),
        }
    }

    /// The members (not folders) the directory lists, in order.
    pub fn members(&self) -> Vec<Member> {
        match self {
            Archive::Zip(z) => z.members().collect(),
            #[cfg(not(target_arch = "wasm32"))]
            Archive::SevenZ(s) => s.members(),
        }
    }

    /// The member `name` as the directory lists it (as [`Archive::read`] finds it).
    pub fn member(&self, name: &str) -> Option<Member> {
        match self {
            Archive::Zip(z) => z.member(name),
            #[cfg(not(target_arch = "wasm32"))]
            Archive::SevenZ(s) => s.member(name),
        }
    }

    /// The members stored in the same compressed block as `name` (itself included), when reading
    /// one decodes them all and they stay in memory for a while: a solid 7z block. Empty otherwise.
    pub fn block_mates(&self, name: &str) -> Vec<Member> {
        #[cfg(target_arch = "wasm32")]
        let _ = name;
        match self {
            Archive::Zip(_) => Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            Archive::SevenZ(s) => s.block_mates(name),
        }
    }

    /// A member's contents by name (case-insensitive; see [`pick_name`]), checked against its CRC-32.
    pub fn read(&self, name: &str) -> Option<Result<Vec<u8>, String>> {
        match self {
            Archive::Zip(z) => z.read(name),
            #[cfg(not(target_arch = "wasm32"))]
            Archive::SevenZ(s) => s.read(name),
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::find;

    /// A set's archive is `<set>.zip`, else `<set>.7z`, in the folder asked (not below it).
    #[test]
    fn a_sets_archive_is_its_zip_else_its_7z() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../out/scratch/archive-find-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        assert_eq!(find(&dir, "a"), None);
        std::fs::write(dir.join("sub/a.zip"), b"").unwrap();
        assert_eq!(find(&dir, "a"), None, "not in a folder below");
        std::fs::write(dir.join("a.7z"), b"").unwrap();
        assert_eq!(find(&dir, "a"), Some(dir.join("a.7z")));
        std::fs::write(dir.join("a.zip"), b"").unwrap();
        assert_eq!(find(&dir, "a"), Some(dir.join("a.zip")));
        std::fs::create_dir_all(dir.join("b.zip")).unwrap();
        assert_eq!(find(&dir, "b"), None, "a folder is no archive");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
