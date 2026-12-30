//! Which lumap the website's docs describe: the version of the workspace, so a release cannot
//! leave the site behind.

use super::nav::Nav;

/// The `version` of `[workspace.package]` in the root `Cargo.toml`.
pub fn of_workspace(cargo_toml: &str) -> Option<String> {
    let parsed: toml::Table = toml::from_str(cargo_toml).ok()?;
    parsed
        .get("workspace")?
        .get("package")?
        .get("version")?
        .as_str()
        .map(str::to_owned)
}

/// `docs/reference/whats-new/0-14.md` for 0.14.2, from `docs/`.
pub fn whats_new(version: &str) -> String {
    let mut parts = version.split('.');
    format!(
        "reference/whats-new/{}-{}.md",
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or_default()
    )
}

/// Every `v1.2.3` of `page` that is not `version`, and a What's new page that is not written.
pub fn problems(version: &str, front_page: &str, nav: &Nav) -> Vec<String> {
    let mut out: Vec<String> = front_page
        .lines()
        .enumerate()
        .flat_map(|(i, line)| named(line).into_iter().map(move |v| (i + 1, v)))
        .filter(|(_, v)| v != version)
        .map(|(line, v)| {
            format!("site/index.html:{line}: says v{v}, and Cargo.toml says {version}")
        })
        .collect();
    let page = whats_new(version);
    if nav.page(&page).is_none() {
        out.push(format!(
            "docs/{page} is not in docs/nav.json: write what is new in lumap {version} for the people who use it"
        ));
    }
    out
}

/// The versions written `v1.2.3` in a line.
fn named(line: &str) -> Vec<String> {
    line.split(|c: char| !c.is_ascii_alphanumeric() && c != '.')
        .filter_map(|word| {
            let number = word.strip_prefix('v')?.trim_end_matches('.');
            let parts: Vec<&str> = number.split('.').collect();
            let whole = parts.len() == 3 && parts.iter().all(|p| p.parse::<u32>().is_ok());
            whole.then(|| number.to_string())
        })
        .collect()
}
