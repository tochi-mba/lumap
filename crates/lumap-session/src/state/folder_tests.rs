use super::folder_of;

#[test]
fn a_show_opened_by_its_bare_name_looks_for_its_content_in_an_absolute_folder() {
    for path in [Some(std::path::Path::new("show.lumap.toml")), None] {
        let base = folder_of(path);
        assert!(base.is_absolute() && base == std::path::absolute(".").unwrap());
    }
    let nested = folder_of(Some(std::path::Path::new("shows/a.lumap.toml")));
    assert!(nested.is_absolute() && nested.ends_with("shows"));
}
