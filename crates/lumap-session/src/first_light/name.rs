//! What the show made by [First light](super) is called, and where it goes.

use std::path::{Path, PathBuf};

/// The room it is called after until somebody gives it another name.
pub const ROOM: &str = "Living room";

/// The most shows of one name in one folder.
const MOST: usize = 1000;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The name of a show made in month `month` (1 to 12) on day `day`: "Living room, 15 December".
#[must_use]
pub fn called(month: u32, day: u32) -> String {
    let month = (month as usize)
        .checked_sub(1)
        .and_then(|m| MONTHS.get(m).copied());
    month.map_or_else(
        || ROOM.to_string(),
        |month| format!("{ROOM}, {day} {month}"),
    )
}

/// The first name like `name` that `folder` has no show of (`name`, then `name 2` and so on),
/// and its file. A show that is there is never written over.
#[must_use]
pub fn free(folder: &Path, name: &str) -> Option<(String, PathBuf)> {
    std::iter::once(name.to_string())
        .chain((2..MOST).map(|n| format!("{name} {n}")))
        .map(|name| {
            let file = folder.join(format!("{name}.lumap.toml"));
            (name, file)
        })
        .find(|(_, file)| !file.exists())
}

/// Where a file is, as somebody would say it: its last two folders, "Documents, lumap".
#[must_use]
pub fn place(file: &Path) -> String {
    let folders: Vec<String> = file
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .filter_map(|c| match c {
            std::path::Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    let last = folders.len().saturating_sub(2);
    folders[last..].join(", ")
}

/// The name of the show in `file`, without what a file name ends in.
#[must_use]
pub fn of(file: &Path) -> String {
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    name.strip_suffix(".lumap.toml")
        .unwrap_or(&name)
        .to_string()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_show_is_called_after_its_room_and_day() {
        assert_eq!(called(12, 15), "Living room, 15 December");
        assert_eq!(called(1, 1), "Living room, 1 January");
        // A clock that says nothing sensible still gives it a name.
        assert_eq!(called(0, 7), "Living room");
        assert_eq!(called(13, 7), "Living room");
    }

    #[test]
    fn a_name_that_is_taken_gets_a_number_and_the_show_there_stays() {
        let dir = tempfile::tempdir().unwrap();
        let name = called(12, 15);
        let (first, file) = free(dir.path(), &name).unwrap();
        assert_eq!(first, name);
        assert_eq!(of(&file), name);
        std::fs::write(&file, "one").unwrap();
        let (second, other) = free(dir.path(), &name).unwrap();
        assert_eq!(second, "Living room, 15 December 2");
        std::fs::write(&other, "two").unwrap();
        let (third, _) = free(dir.path(), &name).unwrap();
        assert_eq!(third, "Living room, 15 December 3");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "one");
        // A folder that is not there yet has every name free.
        assert!(free(&dir.path().join("lumap"), &name).is_some());
    }

    #[test]
    fn a_place_is_said_by_its_last_two_folders() {
        let file = Path::new("home")
            .join("ada")
            .join("Documents")
            .join("lumap");
        assert_eq!(place(&file.join("a.lumap.toml")), "Documents, lumap");
        assert_eq!(place(Path::new("a.lumap.toml")), "");
        assert_eq!(of(Path::new("notes.txt")), "notes.txt");
    }
}
