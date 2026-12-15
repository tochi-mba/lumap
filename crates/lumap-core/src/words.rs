//! Words for what people read.

/// `n` things, in words: "1 cue", "3 cues", "2 entries", "2 boxes".
pub fn count(n: usize, one: &str) -> String {
    if n == 1 {
        return format!("1 {one}");
    }
    let before_y = one
        .strip_suffix('y')
        .filter(|stem| !stem.ends_with(['a', 'e', 'i', 'o', 'u']));
    if let Some(stem) = before_y {
        format!("{n} {stem}ies")
    } else if one.ends_with(['s', 'x']) || one.ends_with("ch") || one.ends_with("sh") {
        format!("{n} {one}es")
    } else {
        format!("{n} {one}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_is_one_and_the_rest_are_many() {
        assert_eq!(count(1, "cue"), "1 cue");
        assert_eq!(count(0, "cue"), "0 cues");
        assert_eq!(count(2, "projector window"), "2 projector windows");
        assert_eq!(count(2, "entry"), "2 entries");
        assert_eq!(count(1, "entry"), "1 entry");
        assert_eq!(count(3, "display"), "3 displays");
        assert_eq!(count(2, "box"), "2 boxes");
        assert_eq!(count(2, "switch"), "2 switches");
    }
}
