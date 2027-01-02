//! The names a frame file can have so the player looks it up
//! (docs/bezels-reference.md, "Which frame is used"): a set name,
//! `kind-<cabinet>`, `board-<revision>`, `board-model2` or `default`.

/// The image types a frame may have, in the order the player tries them.
pub const EXTENSIONS: [&str; 4] = ["png", "webp", "jpg", "jpeg"];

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
        // A Model 3 set is looked up by its own name too (its settings are
        // under `model3/SET`, its frame is plain `SET`: no set name is both).
        Err(_) => romset::catalogue::find(stem).map_or(NameKind::Unknown, |e| NameKind::Set(e.id)),
    }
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
        assert_eq!(classify("frame-deck"), NameKind::Unknown);
        assert_eq!(classify("scud"), NameKind::Set("scud"));
        assert_eq!(classify("vf3"), NameKind::Set("vf3"));
        assert_eq!(classify("board-model3"), NameKind::Board("model3".into()));
    }

    #[test]
    fn every_cabinet_and_board_slug_classifies_as_itself() {
        for s in cabinet_slugs() {
            assert!(matches!(classify(&format!("kind-{s}")), NameKind::Kind(_)), "{s}");
        }
        for s in board_slugs() {
            assert!(matches!(classify(&format!("board-{s}")), NameKind::Board(_)), "{s}");
        }
    }
}
