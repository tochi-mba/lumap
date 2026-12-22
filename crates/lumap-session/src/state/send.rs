//! The open show, as it goes to somebody else (see `crate::pack`).

use super::Editor;
use crate::pack::{Show, TRYING};

impl Editor {
    /// The show as saving it now would write it, to be packed. Changes nobody saved go along;
    /// nothing in the editor changes.
    ///
    /// # Errors
    /// [`TRYING`] while a rule is tried: what is only tried is never in a file.
    pub fn show_to_send(&self) -> Result<Show, String> {
        if self.trying_a_rule() {
            return Err(TRYING.into());
        }
        Ok(Show {
            project: self.for_the_file(&self.project),
            file: self.path.clone(),
            newer: self.what_saving_loses(),
        })
    }
}
