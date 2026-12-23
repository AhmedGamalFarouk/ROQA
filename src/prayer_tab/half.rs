//! The clock's half-day word, apart from its figures.

/// A clock time and its half-day word ("5:15 AM", or "AM 5:15" where the locale writes it first). A time with
/// digits at both ends ("17 h 15") has no such word.
pub fn split_half(at: &str) -> (&str, &str) {
    let word = |part: &str| !part.chars().any(char::is_numeric);
    // From the first space for a word after the time, so a two-word one ("p. m.") stays whole.
    if let Some((time, half)) = at.split_once(' ').filter(|(_, half)| word(half)) {
        (time, half)
    } else if let Some((half, time)) = at.rsplit_once(' ').filter(|(half, _)| word(half)) {
        (time, half)
    } else {
        (at, "")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_half_day_word_is_the_end_without_digits() {
        assert_eq!(split_half("5:15 AM"), ("5:15", "AM"));
        assert_eq!(split_half("AM 5:15"), ("5:15", "AM"));
        assert_eq!(split_half("5:15 p. m."), ("5:15", "p. m."));
        assert_eq!(split_half("p. m. 5:15"), ("5:15", "p. m."));
        assert_eq!(split_half("5:15"), ("5:15", ""));
        assert_eq!(split_half("17 h 15"), ("17 h 15", ""));
    }
}
