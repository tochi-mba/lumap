//! Where a show file that does not open goes wrong: the line, the column and the field, for
//! `lumap validate`, and the JSON line each thing it finds is told as with `--json`.

use lumap_core::project::widget::repair_widget_sources;
use lumap_core::project::Project;
use std::path::Path;

/// The first thing that keeps a file from opening.
#[derive(Debug, PartialEq, Eq)]
pub struct Fault {
    /// Line in the file, from 1.
    pub line: usize,
    /// Character in the line, from 1.
    pub column: usize,
    /// The field with the wrong value (`surfaces.opacity`), when that is what is wrong.
    pub field: Option<String>,
    /// What is wrong, in words.
    pub what: String,
}

/// Finds in `text` why it did not open. `None` when the place is not known.
pub fn find(text: &str) -> Option<Fault> {
    let read = repair_widget_sources(text);
    let why = match toml::from_str::<toml::Table>(&read) {
        Err(e) => e,
        Ok(doc) => {
            // Opening reads a table, which has lost its lines, so the text is read again
            // straight into a show. Not a file from before version 1: that has other fields.
            let version = doc.get("schema_version")?;
            if version.as_integer() == Some(0) {
                return None;
            }
            toml::from_str::<Project>(&read).err()?
        }
    };
    let before = read.get(..why.span()?.start)?;
    // Without the text beside it, the parser names the field of this very error. Never taken
    // from what opening said: that may be about another field with the same wrong value.
    let mut alone = why;
    alone.set_input(None);
    let alone = alone.to_string();
    let (message, field) = parts(&alone);
    Some(Fault {
        line: before.matches('\n').count() + 1,
        column: before.chars().rev().take_while(|c| *c != '\n').count() + 1,
        what: in_words(message, field),
        field: field.map(str::to_string),
    })
}

/// What opening a file `said`, for when [`find`] knows no place: the field and what is wrong
/// with it, without the value.
pub fn without_value(said: &str) -> String {
    let (message, field) = parts(said);
    in_words(message, field)
}

/// The parser's message and the field it names on a line of its own. A parser that words this
/// differently names no field.
fn parts(said: &str) -> (&str, Option<&str>) {
    let said = said.trim_end();
    said.rsplit_once("\nin `")
        .and_then(|(message, field)| Some((message, Some(field.strip_suffix('`')?))))
        .unwrap_or((said, None))
}

/// The parser's message as a sentence about `field`. Neither the line of the file nor the value
/// is ever quoted, only what kind of value it is: it may be a token or a camera's password.
fn in_words(message: &str, field: Option<&str>) -> String {
    let name = field.unwrap_or("this value");
    if let Some((_, known)) = message
        .strip_prefix("unknown variant `")
        .and_then(|rest| rest.rsplit_once("`, expected "))
    {
        return format!("{name} must be {known}");
    }
    let wrong = ["invalid type: ", "invalid value: "]
        .iter()
        .find_map(|lead| message.strip_prefix(lead))
        .and_then(|rest| rest.rsplit_once(", expected "));
    match (wrong, field) {
        (Some((found, wanted)), _) => {
            let wanted = match wanted {
                "f32" | "f64" => "a number",
                "u8" | "u16" | "u32" | "u64" | "usize" => "a whole number, 0 or more",
                "i32" | "i64" => "a whole number",
                "a boolean" => "true or false",
                other => other,
            };
            // `string "high"`, `integer `5``: the kind, then the value.
            let kind = found.split(['`', '"']).next().unwrap_or_default().trim();
            if message.starts_with("invalid value") {
                format!("{name} must be {wanted}: this {kind} does not fit")
            } else {
                format!("{name} must be {wanted}, not {kind}")
            }
        }
        (None, Some(field)) => format!("{field}: {}", unquoted(message)),
        (None, None) => message.to_string(),
    }
}

/// `message` with what stands between its first and last double quote left out: lumap's own
/// checks quote the value there.
fn unquoted(message: &str) -> String {
    match (message.find('"'), message.rfind('"')) {
        (Some(first), Some(last)) if first < last => {
            format!("{}...{}", &message[..=first], &message[last..])
        }
        _ => message.to_string(),
    }
}

/// One thing `lumap validate --json` found, as one line of JSON. What is not known is null.
pub fn json_line(severity: &str, file: &Path, message: &str, at: Option<&Fault>) -> String {
    serde_json::json!({
        "severity": severity,
        "file": file.display().to_string(),
        "line": at.map(|f| f.line),
        "column": at.map(|f| f.column),
        "field": at.and_then(|f| f.field.as_deref()),
        "message": message,
    })
    .to_string()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Where [`find`] says `text`, which does not open, goes wrong.
    fn opened(text: &str) -> Option<Fault> {
        assert!(Project::from_toml(text).is_err(), "it opens");
        find(text)
    }

    #[test]
    fn a_wrong_value_is_told_by_its_kind_and_never_quoted() {
        let target = "schema_version = 2\n[[smart_home.targets]]\nid = \"ha\"\n";
        let fault = opened(&format!("{target}bearer_token = 98765\n")).unwrap();
        assert_eq!(fault.line, 4);
        assert_eq!(
            fault.what,
            "smart_home.targets.bearer_token must be a string, not integer"
        );
        // A camera's address where a number belongs.
        let fault = opened("schema_version = 2\nmaster = \"rtsp://me:98765@cam/1\"\n").unwrap();
        assert_eq!(fault.what, "master must be a number, not string");
        for (said, told) in [
            // Without a place, as opening says it.
            (
                "invalid type: string \"98765\", expected f32\nin `surfaces.opacity`\n",
                "surfaces.opacity must be a number, not string",
            ),
            (
                "invalid value: integer `-98765`, expected u32\nin `outputs.width`\n",
                "outputs.width must be a whole number, 0 or more: this integer does not fit",
            ),
            (
                "unknown variant `98765`, expected `a` or `b`\nin `sources.kind`\n",
                "sources.kind must be `a` or `b`",
            ),
            (
                "no controller role is called \"98\"765\"\nin `pads.role`\n",
                "pads.role: no controller role is called \"...\"",
            ),
            // A parser that words it another way: no field, and still no value.
            (
                "invalid type: string \"98765\", expected f32 (at surfaces.opacity)",
                "this value must be f32 (at surfaces.opacity), not string",
            ),
        ] {
            assert_eq!(without_value(said), told, "{said}");
        }
    }

    #[test]
    fn of_two_fields_with_the_same_wrong_value_the_one_on_the_line_is_named() {
        // The file's order is surfaces first; opening reads the tables by name, outputs first.
        let surface = "[[surfaces]]\nid = \"w\"\noutput = \"o\"\nsource = \"s\"\nopacity = true\n";
        let output =
            "[[outputs]]\nid = \"o\"\nwidth = 64\nheight = 36\n[outputs.color]\ngamma = true\n";
        let fault = opened(&format!("schema_version = 2\n{surface}{output}")).unwrap();
        assert_eq!(fault.line, 6);
        assert_eq!(fault.field.as_deref(), Some("surfaces.opacity"));
    }

    #[test]
    fn a_missing_field_and_a_version_that_is_no_number_have_a_line() {
        let fault = opened("schema_version = 2\n\n[[surfaces]]\nid = \"wall\"\n").unwrap();
        assert_eq!(fault.line, 3);
        assert!(fault.what.contains("missing field"), "{fault:?}");
        let fault = opened("name = \"x\"\nschema_version = \"two\"\n").unwrap();
        assert_eq!((fault.line, fault.column), (2, 18));
    }

    #[test]
    fn an_old_file_is_told_without_a_line() {
        // `size` became width and height in version 1: the line of another fault would be wrong.
        assert_eq!(
            opened("[[outputs]]\nid = \"a\"\nsize = [\"wide\", 360]\n"),
            None
        );
    }
}
