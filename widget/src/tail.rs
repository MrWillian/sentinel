//! Fitting the end of a session excerpt into the space a card has (AJU-02).
//!
//! The owner reads what the session answered last, so the hidden part is the
//! beginning: the result is `…` followed by the longest end that fits
//! (AD-041). Pure: the caller supplies the measurement.

/// What marks a clipped start. Kept here so the card never adds its own.
pub const ELLIPSIS: char = '…';

/// Returns `text` as it is when it fits, otherwise `…` and the longest end of
/// `text` that fits.
///
/// The cut lands at the start of a word when one fits, because `…mundo.` reads
/// better than `…ndo.`; a single word longer than the space is cut between
/// characters, so `…` always carries as much as the width allows.
pub fn fit(text: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(text) {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    // Largest suffix that fits. The candidate only grows with the suffix, so a
    // binary search over the length is safe.
    let (mut lo, mut hi) = (0usize, chars.len());
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if fits(&with_ellipsis(&chars[chars.len() - mid..])) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    // Prefer starting at a word: shorten to the next one. When the text has no
    // word break after the cut (one long word), the character cut stands.
    let mut start = chars.len() - lo;
    let mut word_start = start;
    while word_start < chars.len() && !starts_a_word(&chars, word_start) {
        word_start += 1;
    }
    if word_start < chars.len() {
        start = word_start;
    }
    with_ellipsis(&chars[start..])
}

fn with_ellipsis(chars: &[char]) -> String {
    let mut text = String::with_capacity(chars.len() + 1);
    text.push(ELLIPSIS);
    text.extend(chars);
    text
}

/// A word starts here when the character before it is a space and this one is
/// not: `… palavra`, never `…  palavra`.
fn starts_a_word(chars: &[char], index: usize) -> bool {
    index > 0 && chars[index - 1].is_whitespace() && !chars[index].is_whitespace()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stand-in for a text layout: fits when it is at most `limit` chars.
    fn up_to(limit: usize) -> impl Fn(&str) -> bool {
        move |text: &str| text.chars().count() <= limit
    }

    #[test]
    fn text_that_fits_is_unchanged() {
        assert_eq!(fit("resposta curta", up_to(20)), "resposta curta");
        assert_eq!(
            fit("resposta curta", up_to(14)),
            "resposta curta",
            "exactly the room is still room"
        );
    }

    #[test]
    fn long_text_keeps_the_end_with_a_leading_ellipsis() {
        let text = "abc def ghi jkl";
        let fitted = fit(text, up_to(12));
        assert_eq!(fitted, "…def ghi jkl");
        assert!(fitted.starts_with(ELLIPSIS), "{fitted}");
        assert!(text.ends_with(fitted.trim_start_matches(ELLIPSIS)));
    }

    #[test]
    fn the_cut_lands_at_the_start_of_a_word() {
        // The longest piece that fits would cut inside "fghij"; the word start
        // wins even though it carries less.
        assert_eq!(fit("abcdefghij klm", up_to(10)), "…klm");
    }

    #[test]
    fn a_single_long_word_is_cut_by_characters() {
        let text = "a".repeat(200);
        let fitted = fit(&text, up_to(20));
        assert_eq!(fitted.chars().count(), 20, "{fitted:?}");
        assert!(fitted.starts_with(ELLIPSIS), "{}", &fitted[..4]);
        assert_eq!(&fitted[ELLIPSIS.len_utf8()..], "a".repeat(19));
    }

    #[test]
    fn accents_and_emoji_do_not_break_the_text() {
        let text = "ação concluída com sucesso 👋🏽 e mais texto";
        let fitted = fit(text, up_to(16));
        assert!(fitted.starts_with(ELLIPSIS), "{fitted}");
        // Every cut is a char boundary by construction: indexing the result
        // would panic otherwise.
        assert!(
            text.ends_with(fitted.trim_start_matches(ELLIPSIS)),
            "{fitted:?} is not an end of the text"
        );
        assert!(fitted.chars().count() <= 16, "{fitted:?}");
    }

    #[test]
    fn a_space_too_narrow_for_anything_still_shows_the_ellipsis() {
        assert_eq!(fit("qualquer coisa", up_to(0)), "…");
    }
}
