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

/// Finds in `text` why it did not open, where opening it said `said`. `None` when the place is
/// not known.
pub fn find(text: &str, said: &str) -> Option<Fault> {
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
    let field = said
        .strip_prefix(why.message())
        .and_then(|rest| rest.trim().strip_prefix("in `"))
        .and_then(|rest| rest.strip_suffix('`'))
        .map(str::to_string);
    Some(Fault {
        line: before.matches('\n').count() + 1,
        column: before.chars().rev().take_while(|c| *c != '\n').count() + 1,
        what: in_words(why.message(), field.as_deref()),
        field,
    })
}

/// The parser's message as a sentence about `field`. The line of the file is never quoted: it
/// may hold a token.
fn in_words(message: &str, field: Option<&str>) -> String {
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
            format!(
                "{} must be {wanted}, not {found}",
                field.unwrap_or("this value")
            )
        }
        (None, Some(field)) => format!("{field}: {message}"),
        (None, None) => message.to_string(),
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

    /// What opening `text` says, and where [`find`] says it is.
    fn opened(text: &str) -> Option<Fault> {
        let lumap_core::project::ProjectError::Parse(said) = Project::from_toml(text).unwrap_err()
        else {
            panic!("it is not a parse error")
        };
        find(text, &said)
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
