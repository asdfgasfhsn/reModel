//! The names a frame file can have so the player looks it up
//! (docs/bezels-reference.md, "Which frame is used"): a set name,
//! `kind-<cabinet>`, `board-<revision>`, `board-model2` or `default`.

use std::path::Path;

/// The image types a frame may have, in the order the player tries them.
pub const EXTENSIONS: [&str; 4] = ["png", "webp", "jpg", "jpeg"];

/// Cabinet-kind names that were used in earlier builds and are no longer
/// looked up, and the cabinet each became when there is exactly one.
pub const RETIRED_KINDS: [(&str, Option<&str>); 4] =
    [("racing", Some("driving")), ("fighting", None), ("shooting", None), ("sports", None)];

/// What a frame's file name (without its extension) means to the lookup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameKind {
    /// A game's set name: that game and its versions.
    Set(&'static str),
    /// `kind-<cabinet>` with a cabinet slug the games have.
    Kind(romset::Cabinet),
    /// `board-<revision>` or `board-model2`: the slug.
    Board(String),
    /// `default`.
    Default,
    /// `kind-` plus a name that was once used (`racing`) and is no longer looked up.
    Retired { old: String, new: Option<&'static str> },
    /// `kind-` plus something that is not a cabinet slug.
    BadKind(String),
    /// `board-` plus something that is not a board slug.
    BadBoard(String),
    /// Anything else: never looked up (it can still be picked in the Frame row).
    Unknown,
}

/// The board slugs there are: the family's and each confirmed revision's.
pub fn board_slugs() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = romset::BoardFamily::ALL.iter().map(|f| f.slug()).collect();
    for b in [romset::Board::Model2, romset::Board::Model2A, romset::Board::Model2B, romset::Board::Model2C] {
        v.extend(b.slug());
    }
    v
}

/// The cabinet slugs there are, as `kind-<slug>` takes them.
pub fn cabinet_slugs() -> Vec<&'static str> {
    romset::Cabinet::ALL.iter().map(|c| c.slug()).collect()
}

/// What `stem` (a file name without its extension, as the player compares it)
/// is to the lookup.
pub fn classify(stem: &str) -> NameKind {
    if stem == "default" {
        return NameKind::Default;
    }
    if let Some(slug) = stem.strip_prefix("kind-") {
        if let Some(c) = romset::Cabinet::from_slug(slug) {
            return NameKind::Kind(c);
        }
        if let Some((_, new)) = RETIRED_KINDS.iter().find(|(old, _)| *old == slug) {
            return NameKind::Retired { old: slug.to_string(), new: *new };
        }
        return NameKind::BadKind(slug.to_string());
    }
    if let Some(slug) = stem.strip_prefix("board-") {
        return if board_slugs().contains(&slug) {
            NameKind::Board(slug.to_string())
        } else {
            NameKind::BadBoard(slug.to_string())
        };
    }
    match romset::games::find(stem) {
        Ok(g) => NameKind::Set(g.id),
        Err(_) => NameKind::Unknown,
    }
}

/// The advice for a retired kind name: what to rename it to.
pub fn retired_advice(old: &str, new: Option<&str>) -> String {
    match new {
        Some(n) => format!("kind-{old} was renamed to kind-{n}"),
        None => format!("kind-{old} has no one new name: rename it to kind-<cabinet>, see docs/bezels-reference.md"),
    }
}

/// One log line for each frame file in `dir` with a retired `kind-` name
/// (`kind-racing.png`), in file-name order: the lines the player logs, so a
/// frame that is silently never found is said once.
pub fn retired_notices(dir: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<String> = rd
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    names
        .into_iter()
        .filter_map(|n| {
            let (stem, ext) = n.rsplit_once('.')?;
            if !EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) {
                return None;
            }
            match classify(stem) {
                NameKind::Retired { old, new } => {
                    let to = match new {
                        Some(n) => format!("kind-{n}.{ext}"),
                        None => format!("kind-<cabinet>.{ext}, see docs/bezels-reference.md"),
                    };
                    Some(format!("bezel: {n} is not looked up any more ({old} is a retired kind); rename it to {to}"))
                }
                _ => None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_classified_as_the_lookup_reads_them() {
        assert_eq!(classify("daytona"), NameKind::Set("daytona"));
        assert_eq!(classify("default"), NameKind::Default);
        assert!(matches!(classify("kind-driving"), NameKind::Kind(_)));
        assert_eq!(classify("board-model2a"), NameKind::Board("model2a".into()));
        assert_eq!(classify("board-model2"), NameKind::Board("model2".into()));
        assert_eq!(classify("board-nosuch"), NameKind::BadBoard("nosuch".into()));
        assert_eq!(classify("kind-boat"), NameKind::BadKind("boat".into()));
        assert_eq!(classify("kind-racing"), NameKind::Retired { old: "racing".into(), new: Some("driving") });
        assert_eq!(classify("kind-fighting"), NameKind::Retired { old: "fighting".into(), new: None });
        assert_eq!(classify("frame-deck"), NameKind::Unknown);
    }

    #[test]
    fn retired_files_get_one_line_each_naming_the_new_file() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/test-bezel-names");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for n in ["kind-racing.png", "kind-sports.jpeg", "kind-driving.png", "kind-racing.txt", "daytona.png"] {
            std::fs::write(d.join(n), b"x").unwrap();
        }
        let v = retired_notices(&d);
        assert_eq!(v.len(), 2, "{v:?}");
        assert!(v[0].contains("kind-racing.png") && v[0].ends_with("rename it to kind-driving.png"), "{v:?}");
        assert!(
            v[1].contains("kind-sports.jpeg") && v[1].contains("kind-<cabinet>.jpeg, see docs/bezels-reference.md"),
            "{v:?}"
        );
        assert!(retired_notices(&d.join("missing")).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn every_cabinet_and_board_slug_classifies_as_itself() {
        for s in cabinet_slugs() {
            assert!(matches!(classify(&format!("kind-{s}")), NameKind::Kind(_)), "{s}");
        }
        for s in board_slugs() {
            assert!(matches!(classify(&format!("board-{s}")), NameKind::Board(_)), "{s}");
        }
        for (old, _) in RETIRED_KINDS {
            assert!(!cabinet_slugs().contains(&old), "{old} is a retired name and a cabinet");
        }
    }
}
