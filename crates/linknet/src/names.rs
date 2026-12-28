//! Player user names: what a player is called in the lobby, in the join
//! list and in the status and end messages. A name is only ever shown; it
//! is never part of the machine's state or of any hash.

/// The longest name, in characters.
pub const MAX_NAME: usize = 16;

/// What a player is called until they choose a name.
pub const FALLBACK_NAME: &str = "Player";

/// Whether `c` draws nothing, or only changes how its neighbours are drawn
/// (zero-width characters, direction marks, fillers, variation selectors).
fn unseen(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
        | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}'
        | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}')
}

/// Text from another machine as it may be shown or printed: one line, with no
/// control characters (a terminal obeys them) and nothing that can't be seen.
pub fn clean_text(s: &str) -> String {
    s.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|&c| !c.is_control() && !unseen(c)).collect()
}

/// `s` as a name: cleaned ([`clean_text`]), white space trimmed and
/// collapsed, at most [`MAX_NAME`] characters. May be empty.
pub fn sanitize_name(s: &str) -> String {
    let kept = clean_text(s);
    let words: Vec<&str> = kept.split_whitespace().collect();
    let joined = words.join(" ");
    joined.chars().take(MAX_NAME).collect::<String>().trim_end().to_string()
}

/// The name a player gets until they choose one. Never the computer's or the
/// account's: a name is shown to everyone on the network.
pub fn default_name() -> String {
    FALLBACK_NAME.to_string()
}

/// `s` sanitised, or [`default_name`] if nothing is left.
pub fn name_or_default(s: &str) -> String {
    let n = sanitize_name(s);
    if n.is_empty() {
        default_name()
    } else {
        n
    }
}

/// The names as shown when two players share one: the second "Sam" becomes
/// "Sam (2)", the third "Sam (3)", past any number somebody is called by.
pub fn display_names(names: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(names.len());
    for (i, n) in names.iter().enumerate() {
        let taken = |s: &String| out.contains(s) || names[i + 1..].contains(s) && s != n;
        let numbered = (2..).map(|k| format!("{n} ({k})"));
        let shown = std::iter::once(n.clone()).chain(numbered).find(|s| !taken(s));
        out.push(shown.expect("a number nobody has"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_cleaned() {
        assert_eq!(sanitize_name("  Sam  "), "Sam");
        assert_eq!(sanitize_name("Sa\u{7}m\n"), "Sam");
        assert_eq!(sanitize_name("a   b\tc"), "a b c");
        assert_eq!(sanitize_name("abcdefghijklmnopqrstuvwxyz"), "abcdefghijklmnop");
        assert_eq!(sanitize_name("abcdefghijklmno qrs"), "abcdefghijklmno");
        assert_eq!(sanitize_name("\u{0}\u{1}"), "");
        // Nothing to see is no name, and can't tell two names apart.
        assert_eq!(name_or_default("\u{200b}\u{feff}"), "Player");
        assert_eq!(sanitize_name("S\u{202e}am\u{200b}"), "Sam");
        assert_eq!(sanitize_name("Zoë 太郎"), "Zoë 太郎");
        // Characters, not bytes.
        assert_eq!(sanitize_name(&"é".repeat(40)).chars().count(), MAX_NAME);
    }

    #[test]
    fn a_name_is_always_found() {
        // Not the account's name, which this run has.
        assert_eq!(default_name(), "Player");
        assert_eq!(name_or_default(""), "Player");
        assert_eq!(name_or_default("Kim"), "Kim");
    }

    #[test]
    fn duplicates_are_told_apart() {
        let n: Vec<String> = ["Sam", "Kim", "Sam", "Sam"].iter().map(|s| s.to_string()).collect();
        assert_eq!(display_names(&n), ["Sam", "Kim", "Sam (2)", "Sam (3)"]);
        let n: Vec<String> = ["Sam", "Sam (2)", "Sam"].iter().map(|s| s.to_string()).collect();
        assert_eq!(display_names(&n), ["Sam", "Sam (2)", "Sam (3)"]);
        let n: Vec<String> = ["Sam", "Sam", "Sam (2)"].iter().map(|s| s.to_string()).collect();
        assert_eq!(display_names(&n), ["Sam", "Sam (3)", "Sam (2)"]);
    }

    #[test]
    fn text_from_elsewhere_is_one_plain_line() {
        assert_eq!(clean_text("full\u{1b}[2J\nnow\u{202e}"), "full[2J now");
        assert_eq!(clean_text("dropped: "), "dropped: ");
    }
}
