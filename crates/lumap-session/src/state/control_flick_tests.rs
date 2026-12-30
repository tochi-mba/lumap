//! Unit tests for `Editor::ingest_flick_photos` split from `state/control.rs`.

use super::Editor;
use lumap_control::web::photo_upload::{PhotoFormat, PhotoPurpose, UploadedPhoto};
use lumap_core::project::demo_project;

#[test]
fn guest_flick_never_lands_and_owner_flick_targets_surface() {
    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
    let dir = tempfile::tempdir().unwrap();
    let mut ed = Editor::new(demo_project(), None);
    let wall = ed.project.surfaces[0].id.clone();
    let make = |name: &str, tag: &str| {
        let path = dir.path().join(name);
        std::fs::write(&path, PNG).unwrap();
        UploadedPhoto {
            id: format!("p-{name}"),
            purpose: PhotoPurpose::Flick,
            tag: Some(tag.into()),
            seq: Some(1),
            filename: name.into(),
            format: PhotoFormat::Png,
            bytes: PNG.len(),
            path,
            received_secs: 1,
        }
    };
    let (guest, owner) = (make("g.png", "guest-phone"), make("o.png", &wall));
    let (gp, op) = (guest.path.clone(), owner.path.clone());
    assert_eq!(ed.ingest_flick_photos(vec![guest]), 0);
    assert!(ed.status.contains("A guest sent a photo."));
    assert_eq!(ed.ingest_flick_photos(vec![owner]), 1);
    assert!(!gp.exists() && !op.exists());
}
