//! The part of `cargo xtask check-docs` that keeps the word list of `docs/STYLE.md`: forms the
//! documents no longer use (the old four-step names, "Show Mode", "Content Library") are reported
//! with their file and line, so a new page cannot bring them back.
//!
//! Text in backticks (and in `<code>` on the site) is not read: an address or a file name may
//! say what prose may not. A label the app really shows with one of these words in it goes in
//! [`ALLOWED`].

/// A form the documents do not use, and what to write instead.
#[derive(Debug, Clone, Copy)]
pub struct Banned {
    /// The form, matched as whole words.
    pub form: &'static str,
    /// Whether case matters ("Show Mode" is banned, "show mode" is the word to use).
    pub exact_case: bool,
    /// What to write instead.
    pub instead: &'static str,
}

/// The checked forms of the word list in `docs/STYLE.md`.
pub const BANNED: &[Banned] = &[
    ban("step 1", false, "Rig"),
    ban("step 2", false, "Design"),
    ban("step 3", false, "Design (its Library)"),
    ban("step 4", false, "Perform"),
    ban("step 5", false, "the workspace's name"),
    ban("four steps", false, "the five workspaces"),
    ban("four-step", false, "the five workspaces"),
    ban("setup step", false, "Rig"),
    ban("map step", false, "Design"),
    ban("content step", false, "Design's Library"),
    ban("show step", false, "Perform"),
    ban("Show Mode", true, "show mode"),
    ban("Content Library", true, "Design's Library"),
    ban(
        "widgets library",
        false,
        "Design's Library (its Widgets filter)",
    ),
];

const fn ban(form: &'static str, exact_case: bool, instead: &'static str) -> Banned {
    Banned {
        form,
        exact_case,
        instead,
    }
}

/// Labels the app shows that contain a banned form; they may be quoted.
pub const ALLOWED: &[&str] = &["Go live (Show Mode)"];

/// A line with code spans, `<code>` elements and [`ALLOWED`] labels blanked out.
fn prose(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_tick = false;
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        if rest.starts_with("<code") {
            let end = rest
                .find("</code>")
                .map_or(rest.len(), |e| e + "</code>".len());
            out.push(' ');
            rest = &rest[end..];
            continue;
        }
        if c == '`' {
            in_tick = !in_tick;
            out.push(' ');
        } else if in_tick {
            out.push(' ');
        } else {
            out.push(c);
        }
        rest = &rest[c.len_utf8()..];
    }
    for allowed in ALLOWED {
        out = out.replace(allowed, " ");
    }
    out
}

/// Whether `form` is in `text` as whole words.
fn has_words(text: &str, form: &str, exact_case: bool) -> bool {
    let (hay, needle) = if exact_case {
        (text.to_string(), form.to_string())
    } else {
        (text.to_lowercase(), form.to_lowercase())
    };
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    hay.match_indices(needle.as_str()).any(|(at, _)| {
        !word(hay[..at].chars().next_back()) && !word(hay[at + needle.len()..].chars().next())
    })
}

/// Every banned form in a document, as `file:line: ...`.
#[must_use]
pub fn banned_words(file: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let mut fenced = false;
    for (idx, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let plain = prose(line);
        for b in BANNED {
            if has_words(&plain, b.form, b.exact_case) {
                problems.push(format!(
                    "{file}:{}: says \"{}\"; write {} (the word list in docs/STYLE.md)",
                    idx + 1,
                    b.form,
                    b.instead
                ));
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_step_names_are_reported_with_file_and_line() {
        let text = "Open Rig.\nIn Step 4, Show, press GO.\nThe *Step 0 - Pre-Flight Check* card.\nOn the Show step.\n";
        let found = banned_words("docs/x.md", text);
        assert_eq!(
            found,
            [
                "docs/x.md:2: says \"step 4\"; write Perform (the word list in docs/STYLE.md)",
                "docs/x.md:4: says \"show step\"; write Perform (the word list in docs/STYLE.md)",
            ]
        );
    }

    #[test]
    fn code_fences_allowed_labels_and_case_are_respected() {
        let text = "Locked show mode.\n`Show Mode` in code\n<code>step 4</code>\n```\nstep 4\n```\n*Go live (Show Mode)*\nEnter Show Mode.\nthe content library palette entry\nfootstep 40\n";
        let found = banned_words("site/docs.html", text);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("site/docs.html:8:"), "{found:?}");
    }
}
