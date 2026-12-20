//! No secrets in the repository: a key that is committed is a key that is public.
//!
//! lumap is written largely by agents that handle the owner's keys (the companion's API key,
//! the GitHub token of whoever pushes), so a pasted key is one careless commit away. This check
//! reads every tracked text file and refuses the shapes real keys have: an Anthropic, `OpenAI`,
//! `GitHub`, AWS, Google or Slack key, and a PEM private key. It looks at shapes, not at names,
//! so a field called `token` holding a made-up test value is left alone.
//!
//! A test that needs a key-shaped string builds it at run time (`format!` or `repeat`), as this
//! file's own tests do, so that no source line ever holds one.

use anyhow::{bail, Context};
use std::path::Path;
use std::process::Command;

/// A kind of key: what it starts with and what follows.
struct Shape {
    /// What to call it in the error.
    name: &'static str,
    /// The fixed start of the key.
    prefix: &'static str,
    /// The fewest characters of `body` that follow the prefix in a real key.
    min: usize,
    /// The characters the rest of the key is made of.
    body: fn(char) -> bool,
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

fn word_dash(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

fn upper_digit(c: char) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit()
}

/// The key shapes that are refused. Longest prefixes first, so the name is the nearest one.
const SHAPES: &[Shape] = &[
    Shape {
        name: "an Anthropic API key",
        prefix: "sk-ant-",
        min: 20,
        body: word_dash,
    },
    Shape {
        name: "an OpenAI project key",
        prefix: "sk-proj-",
        min: 20,
        body: word_dash,
    },
    Shape {
        name: "an API key",
        prefix: "sk-",
        min: 40,
        body: word,
    },
    Shape {
        name: "a GitHub token",
        prefix: "github_pat_",
        min: 22,
        body: word_dash,
    },
    Shape {
        name: "a GitHub token",
        prefix: "ghp_",
        min: 36,
        body: word,
    },
    Shape {
        name: "a GitHub token",
        prefix: "gho_",
        min: 36,
        body: word,
    },
    Shape {
        name: "a GitHub token",
        prefix: "ghu_",
        min: 36,
        body: word,
    },
    Shape {
        name: "a GitHub token",
        prefix: "ghs_",
        min: 36,
        body: word,
    },
    Shape {
        name: "a GitHub token",
        prefix: "ghr_",
        min: 36,
        body: word,
    },
    Shape {
        name: "an AWS access key",
        prefix: "AKIA",
        min: 16,
        body: upper_digit,
    },
    Shape {
        name: "a Google API key",
        prefix: "AIza",
        min: 35,
        body: word_dash,
    },
    Shape {
        name: "a Slack token",
        prefix: "xoxb-",
        min: 10,
        body: word_dash,
    },
    Shape {
        name: "a Slack token",
        prefix: "xoxp-",
        min: 10,
        body: word_dash,
    },
];

/// The two halves of a PEM private key's first line, apart so this file does not hold one.
const PEM: (&str, &str) = ("-----BEGIN ", "PRIVATE KEY-----");

/// What kind of secret `line` holds, if it holds one.
#[must_use]
pub fn secret_in(line: &str) -> Option<&'static str> {
    if let Some(at) = line.find(PEM.0) {
        // Only a kind of key stands between the halves: "RSA ", "EC ", "OPENSSH " or nothing.
        let rest = &line[at + PEM.0.len()..];
        let kind = rest.find(PEM.1).map(|end| &rest[..end]);
        if kind.is_some_and(|k| k.chars().all(|c| c.is_ascii_uppercase() || c == ' ')) {
            return Some("a private key");
        }
    }
    for shape in SHAPES {
        for (at, _) in line.match_indices(shape.prefix) {
            // Part of a longer word ("task-", "risk-") is not the start of a key.
            let begins = !line[..at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            let rest = &line[at + shape.prefix.len()..];
            let length = rest.chars().take_while(|c| (shape.body)(*c)).count();
            if begins && length >= shape.min {
                return Some(shape.name);
            }
        }
    }
    None
}

/// Every secret in `text`, as `line number: kind`. The secret itself is never repeated.
#[must_use]
pub fn secrets_in(text: &str) -> Vec<(usize, &'static str)> {
    text.lines()
        .enumerate()
        .filter_map(|(idx, line)| secret_in(line).map(|kind| (idx + 1, kind)))
        .collect()
}

/// The files git tracks under `dir`, as paths from `dir`.
fn tracked(dir: &Path) -> anyhow::Result<Vec<String>> {
    let out = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(dir)
        .output()
        .context("running git ls-files")?;
    if !out.status.success() {
        bail!("git ls-files failed in {}", dir.display());
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect())
}

/// The largest file that is read: a key sits in a source or settings file, not in a picture.
const LARGEST: u64 = 2 * 1024 * 1024;

/// Every secret in the tracked text files under `dir`, as `path:line: kind`.
pub fn check(dir: &Path) -> anyhow::Result<Vec<String>> {
    let mut found = Vec::new();
    for name in tracked(dir)? {
        let path = dir.join(&name);
        let Ok(meta) = std::fs::metadata(&path) else {
            // Deleted in the working tree and not committed yet.
            continue;
        };
        if !meta.is_file() || meta.len() > LARGEST {
            continue;
        }
        // A file that is not text (a picture, a font) holds no key a person pasted.
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for (line, kind) in secrets_in(&text) {
            found.push(format!("{name}:{line}: {kind}"));
        }
    }
    found.sort();
    Ok(found)
}

/// Fails when a tracked file holds something shaped like a real key.
pub fn run(dir: &Path) -> anyhow::Result<()> {
    let bad = check(dir)?;
    if !bad.is_empty() {
        bail!(
            "something shaped like a real key is in the repository. Take it out, and if it was \
             ever committed or pushed, cancel that key where it was issued: it is public now. A \
             test that needs such a string builds it at run time (see xtask/src/secrets.rs):\n{}",
            bad.join("\n")
        );
    }
    println!("==> no keys in the repository");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key-shaped string, made here so that no line of this file holds one.
    fn made(prefix: &str, body: char, n: usize) -> String {
        format!("{prefix}{}", body.to_string().repeat(n))
    }

    #[test]
    fn the_shapes_of_real_keys_are_found_wherever_they_sit_in_a_line() {
        let cases = [
            (made("sk-ant-", 'a', 40), "an Anthropic API key"),
            (made("sk-proj-", 'b', 40), "an OpenAI project key"),
            (made("sk-", 'c', 48), "an API key"),
            (made("github_pat_", 'd', 30), "a GitHub token"),
            (made("ghp_", 'e', 36), "a GitHub token"),
            (made("AKIA", 'F', 16), "an AWS access key"),
            (made("AIza", 'g', 35), "a Google API key"),
            (made("xoxb-", '1', 12), "a Slack token"),
        ];
        for (key, kind) in cases {
            assert_eq!(secret_in(&key), Some(kind), "{kind}");
            assert_eq!(secret_in(&format!("key = \"{key}\"")), Some(kind), "{kind}");
            assert_eq!(
                secret_in(&format!("  ANTHROPIC_API_KEY={key} # mine")),
                Some(kind),
                "{kind}"
            );
        }
        let pem = format!("{}RSA {}", PEM.0, PEM.1);
        assert_eq!(secret_in(&pem), Some("a private key"));
        let plain = format!("{}{}", PEM.0, PEM.1);
        assert_eq!(secret_in(&plain), Some("a private key"));
    }

    #[test]
    fn a_name_a_placeholder_and_a_word_that_only_looks_alike_are_left_alone() {
        // Too short to be real: what the docs write when they show where a key goes.
        assert_eq!(secret_in("ANTHROPIC_API_KEY=sk-ant-..."), None);
        assert_eq!(secret_in(&made("sk-ant-", 'a', 19)), None);
        assert_eq!(
            secret_in("put your key (it starts sk-ant-) in settings"),
            None
        );
        // A field called token, with a made-up value.
        assert_eq!(secret_in("token = \"test-token-0123456789abcdef\""), None);
        // The prefix inside a longer word.
        assert_eq!(secret_in(&made("task-", 'c', 48)), None);
        assert_eq!(secret_in(&made("risk-", 'c', 48)), None);
        assert_eq!(secret_in(&made("my_ghp_", 'e', 36)), None);
        // A checksum is long and hexadecimal, and is not a key.
        assert_eq!(secret_in(&made("checksum = \"", '9', 64)), None);
        // A public key or a certificate is not a private key.
        assert_eq!(secret_in(&format!("{}PUBLIC KEY-----", PEM.0)), None);
        // The two halves named apart in code are not a key.
        assert_eq!(secret_in(&format!("({:?}, {:?})", PEM.0, PEM.1)), None);
    }

    #[test]
    fn every_line_that_holds_one_is_named_by_its_number_and_never_repeated() {
        let key = made("sk-ant-", 'z', 40);
        let text = format!("first line\nkey = \"{key}\"\nthird\n{key}\n");
        let found = secrets_in(&text);
        assert_eq!(
            found,
            vec![(2, "an Anthropic API key"), (4, "an Anthropic API key")]
        );
        // What is reported names the kind and the line; the key itself is not in it.
        assert!(found.iter().all(|(_, kind)| !kind.contains("zzzz")));
    }
}
