//! What each camera is meant to look at: whether it has to see the projectors at all.

use super::camera::CameraSetup;
use super::camera_slot::CameraRole;
use crate::camview::CameraView;
use serde::{Deserialize, Serialize};

/// What a camera looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LooksAt {
    /// The wall the projectors shine on: it must see their light.
    #[default]
    Wall,
    /// The people in the room. Nothing is ever said about the wall it does not see.
    People,
    /// Hands at a desk, to draw with.
    Desk,
}

impl LooksAt {
    /// Every choice, in menu order.
    pub const ALL: [Self; 3] = [Self::Wall, Self::People, Self::Desk];

    /// The choice in words.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Wall => "The wall",
            Self::People => "People in the room",
            Self::Desk => "A desk",
        }
    }
}

impl CameraRole {
    /// What a camera of this role looks at until somebody says otherwise.
    #[must_use]
    pub const fn usually_looks_at(self) -> LooksAt {
        match self {
            Self::Drawing => LooksAt::Desk,
            Self::FilmOnly => LooksAt::People,
            Self::Main | Self::SecondView | Self::AudienceView => LooksAt::Wall,
        }
    }
}

impl CameraSetup {
    /// What the camera the hub opens by `key` looks at.
    #[must_use]
    pub fn looks_at(&self, key: &str) -> LooksAt {
        if let Some(slot) = self.views.iter().find(|v| v.hub_key() == key) {
            return slot
                .looks_at
                .unwrap_or_else(|| slot.role.usually_looks_at());
        }
        if !self.draw_device.is_empty() && self.draw_device == key {
            return LooksAt::Desk;
        }
        self.looks_at.unwrap_or_default()
    }

    /// Says what the camera opened by `key` looks at; one that is no slot is the main camera.
    pub fn set_looks_at(&mut self, key: &str, looks_at: LooksAt) {
        match self.views.iter_mut().find(|v| v.hub_key() == key) {
            Some(slot) => {
                slot.looks_at = (looks_at != slot.role.usually_looks_at()).then_some(looks_at);
            }
            None => self.looks_at = (looks_at != LooksAt::Wall).then_some(looks_at),
        }
    }

    /// The key the hub opens the show's camera by: the slot with the role `Main`, else the one
    /// chosen on the Camera card. Empty when the show has chosen none. Everybody asks this; a
    /// second answer somewhere else scans one camera and watches another.
    #[must_use]
    pub fn main_camera(&self) -> String {
        self.camera_for(CameraRole::Main).unwrap_or_default()
    }

    /// What the show's camera is called: its slot's name, or the device's own.
    #[must_use]
    pub fn main_camera_name(&self) -> String {
        let slot = self.views.iter().find(|v| v.role == CameraRole::Main);
        slot.map_or_else(|| self.device.clone(), |s| s.name.clone())
    }

    /// Makes `device` the show's camera.
    pub fn choose_main_camera(&mut self, device: String) {
        match self.views.iter_mut().find(|v| v.role == CameraRole::Main) {
            Some(slot) => {
                slot.name.clone_from(&device);
                slot.kind = super::CameraKind::Device { device };
            }
            None => self.device = device,
        }
    }

    /// The camera kept for hands at a desk, when it is not the show's camera.
    #[must_use]
    pub fn desk_camera(&self) -> Option<String> {
        self.camera_for(CameraRole::Drawing)
            .filter(|key| *key != self.main_camera())
    }

    /// The extra camera that somebody said watches the people in the room. One that only
    /// films has no such duty.
    #[must_use]
    pub fn people_camera(&self) -> Option<String> {
        self.views
            .iter()
            .filter(|v| v.role != CameraRole::Main && v.looks_at == Some(LooksAt::People))
            .map(super::CameraSlot::hub_key)
            .find(|key| !key.is_empty())
    }

    /// How the picture of the camera opened by `key` is set upright.
    #[must_use]
    pub fn view_of(&self, key: &str) -> CameraView {
        let slot = self.views.iter().find(|v| v.hub_key() == key);
        slot.map_or(self.view, |s| s.view)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::project::{CameraKind, CameraSlot};

    fn slot(device: &str, role: CameraRole) -> CameraSlot {
        CameraSlot {
            id: device.into(),
            name: device.into(),
            kind: CameraKind::Device {
                device: device.into(),
            },
            role,
            view: CameraView {
                turn: 90,
                ..CameraView::default()
            },
            beam_dimming: false,
            looks_at: None,
            night_vision: crate::project::NightVisionMode::default(),
        }
    }

    #[test]
    fn a_camera_looks_at_what_its_role_says_until_somebody_says_otherwise() {
        let mut setup = CameraSetup {
            device: "wall".into(),
            draw_device: "desk".into(),
            views: vec![
                slot("side", CameraRole::SecondView),
                slot("film", CameraRole::FilmOnly),
                slot("pens", CameraRole::Drawing),
            ],
            ..CameraSetup::default()
        };
        for (key, looks_at) in [
            ("wall", LooksAt::Wall),
            ("desk", LooksAt::Desk),
            ("side", LooksAt::Wall),
            ("film", LooksAt::People),
            ("pens", LooksAt::Desk),
        ] {
            assert_eq!(setup.looks_at(key), looks_at, "{key}");
        }
        assert_eq!(setup.view_of("side").turn, 90);
        assert_eq!(setup.view_of("wall").turn, 0);
        let plain = toml::to_string(&setup).unwrap();
        assert!(!plain.contains("looks_at"), "{plain}");

        setup.set_looks_at("wall", LooksAt::People);
        setup.set_looks_at("side", LooksAt::People);
        let kept: CameraSetup = toml::from_str(&toml::to_string(&setup).unwrap()).unwrap();
        assert_eq!(kept.looks_at("wall"), LooksAt::People);
        assert_eq!(kept.looks_at("side"), LooksAt::People);
        setup.set_looks_at("side", LooksAt::Wall);
        assert_eq!(setup.views[0].looks_at, None, "its role says so already");
        assert_eq!(setup.main_camera(), "wall");
        assert_eq!(setup.desk_camera().as_deref(), Some("pens"));
        assert_eq!(setup.people_camera(), None, "one that films has no duty");
        setup.set_looks_at("side", LooksAt::People);
        assert_eq!(setup.people_camera().as_deref(), Some("side"));
        setup.views.push(slot("new", CameraRole::Main));
        assert_eq!(setup.main_camera(), "new", "the role decides");
        setup.choose_main_camera("newer".into());
        assert_eq!(setup.main_camera(), "newer");
        assert_eq!(setup.main_camera_name(), "newer");
        assert_eq!(setup.device, "wall");
        let words = LooksAt::ALL.map(LooksAt::label);
        assert_eq!(words, ["The wall", "People in the room", "A desk"]);
    }
}
