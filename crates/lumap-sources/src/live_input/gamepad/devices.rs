//! Several controllers at once: each pad the hub sees, under an id that stays the same while
//! it is plugged in, out and in again.
//!
//! `DS4Windows` shows one physical pad twice: as `XInput` slot *k* (buttons, sticks, rumble)
//! and as DSU slot *k* on UDP (the same plus touchpad, battery and its MAC address). The two
//! are joined by slot number: a fresh DSU pad in slot *k* is the pad, and `XInput` slot *k* is
//! where its rumble goes. A pad's id is its MAC once the DSU server has told it, remembered
//! for the slot while the slot stays occupied (so a short DSU silence does not change the id),
//! and `slot:k` for a pad that never reported a MAC (an Xbox pad).
//!
//! `XInput` has four slots and no more: that is Windows' limit. A Sony pad past the fourth is
//! still its own controller, read and driven straight over HID ([`super::sony`]).

use super::{GamepadSource, GamepadState};

/// A controller's stable id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControllerKey {
    /// A pad known by its MAC address (reported over DSU).
    Mac([u8; 6]),
    /// A pad known only by its `XInput` slot.
    Slot(u8),
    /// A Sony pad read straight over HID whose MAC is not known, by the helper's handle.
    Hid(u8),
}

impl ControllerKey {
    /// The id kept in the show's role list: `mac:aabbccddeeff` or `slot:0`.
    #[must_use]
    pub fn id(&self) -> String {
        match self {
            Self::Mac(m) => format!(
                "mac:{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
                m[0], m[1], m[2], m[3], m[4], m[5]
            ),
            Self::Slot(k) => format!("slot:{k}"),
            Self::Hid(k) => format!("hid:{k}"),
        }
    }
}

/// One controller the hub sees this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControllerDevice {
    /// Its stable id.
    pub key: ControllerKey,
    /// The slot it sits in (`XInput` or DSU), `0`-based.
    pub slot: u8,
    /// Where its rumble goes: its `XInput` slot, or its Sony HID handle
    /// ([`super::sony::SONY_RUMBLE_BASE`] `+ handle`). `None` when it cannot rumble.
    pub rumble_slot: Option<u8>,
    /// The Sony HID handle its light bar is on (see [`super::GamepadHub::set_lightbar_on`]).
    /// `None` for a pad with no light bar, or one lumap cannot reach.
    pub light: Option<u8>,
    /// Its state (sticks raw).
    pub state: GamepadState,
}

impl ControllerDevice {
    /// The id kept in the show's role list (see [`ControllerKey::id`]).
    #[must_use]
    pub fn id(&self) -> String {
        self.key.id()
    }

    /// A short name for the device card: `Pad 1 (DS4Windows UDP)`.
    #[must_use]
    pub fn label(&self) -> String {
        format!("Pad {} ({})", self.slot + 1, self.state.source.label())
    }
}

/// Joins this frame's fresh `XInput` slots and DSU pads into one list in slot order (DSU pads
/// in slots past 3 last), remembering in `slot_mac` which MAC each occupied slot had.
#[must_use]
pub fn merge_devices(
    xinput: &[Option<GamepadState>; 4],
    dsu: &[(u8, [u8; 6], GamepadState)],
    slot_mac: &mut [Option<[u8; 6]>; 4],
) -> Vec<ControllerDevice> {
    let known = |mac: &[u8; 6]| mac.iter().any(|b| *b != 0);
    let mut out = Vec::new();
    for k in 0..4u8 {
        let i = usize::from(k);
        let x = xinput[i].filter(|s| s.connected);
        let d = dsu
            .iter()
            .find(|(slot, _, s)| *slot == k && s.connected)
            .copied();
        let rumble_slot = x.map(|_| k);
        match (d, x) {
            (Some((_, mac, state)), _) => {
                if known(&mac) {
                    slot_mac[i] = Some(mac);
                }
                out.push(ControllerDevice {
                    key: slot_mac[i].map_or(ControllerKey::Slot(k), ControllerKey::Mac),
                    slot: k,
                    rumble_slot,
                    light: None,
                    state,
                });
            }
            (None, Some(state)) => out.push(ControllerDevice {
                key: slot_mac[i].map_or(ControllerKey::Slot(k), ControllerKey::Mac),
                slot: k,
                rumble_slot,
                light: None,
                state,
            }),
            (None, None) => slot_mac[i] = None,
        }
    }
    for (slot, mac, state) in dsu.iter().filter(|(slot, _, s)| *slot >= 4 && s.connected) {
        out.push(ControllerDevice {
            key: if known(mac) {
                ControllerKey::Mac(*mac)
            } else {
                ControllerKey::Slot(*slot)
            },
            slot: *slot,
            rumble_slot: None,
            light: None,
            state: *state,
        });
    }
    out
}

/// One hint about the controller setup, for the controller card.
pub const NO_PAD: &str = "No controller found. Start DS4Windows, or plug in an Xbox controller.";
/// A DSU pad with no `XInput` twin.
pub const NO_RUMBLE: &str = "A controller reaches lumap over DS4Windows UDP only, so it cannot \
     rumble: turn on DS4Windows' Xbox 360 controller output for it.";
/// `XInput` pads but no DSU server.
pub const NO_UDP: &str = "No DS4Windows UDP server answered on port 26760, so the touchpad and \
     battery are not read: turn on the UDP server in DS4Windows' settings.";
/// Every `XInput` slot taken: Windows has no fifth.
pub const FOUR_XBOX: &str = "Windows lets in four Xbox controllers and all four places are taken \
     (DS4Windows takes one for each of its controllers too). A fifth Xbox controller cannot be \
     reached. A Sony controller can: connect it without DS4Windows.";
/// A `DualSense` light link with no pad read from it (another app holds its input).
pub const DUALSENSE_ALONE: &str = "A DualSense is linked for its light bar but lumap cannot \
     read it: close the app holding it, or start DS4Windows.";

/// What is worth saying about the setup: no pad; a pad that cannot rumble; a pad without its
/// UDP extras. `dsu_heard` is true when the DSU server answered at all recently.
#[must_use]
pub fn diagnose(
    devices: &[ControllerDevice],
    dsu_heard: bool,
    dualsense_link: bool,
) -> Vec<&'static str> {
    let mut hints = Vec::new();
    if devices.is_empty() {
        hints.push(if dualsense_link {
            DUALSENSE_ALONE
        } else {
            NO_PAD
        });
        return hints;
    }
    if devices
        .iter()
        .any(|d| d.rumble_slot.is_none() && d.state.source == GamepadSource::Ds4Udp)
    {
        hints.push(NO_RUMBLE);
    }
    let in_slots = devices
        .iter()
        .filter(|d| d.rumble_slot.is_some_and(|k| k < 4))
        .count();
    if in_slots >= 4 {
        hints.push(FOUR_XBOX);
    }
    if !dsu_heard
        && devices
            .iter()
            .any(|d| d.state.source == GamepadSource::XInput)
    {
        hints.push(NO_UDP);
    }
    hints
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(source: GamepadSource, lt: u8) -> GamepadState {
        GamepadState {
            connected: true,
            source,
            lt,
            ..GamepadState::default()
        }
    }

    const A: [u8; 6] = [0xAA, 1, 2, 3, 4, 5];
    const B: [u8; 6] = [0xBB, 1, 2, 3, 4, 5];

    #[test]
    fn two_ds4windows_pads_stay_two_and_keep_their_own_state() {
        let xinput = [
            Some(pad(GamepadSource::XInput, 1)),
            Some(pad(GamepadSource::XInput, 2)),
            None,
            None,
        ];
        let dsu = [
            (0, A, pad(GamepadSource::Ds4Udp, 10)),
            (1, B, pad(GamepadSource::Ds4Udp, 20)),
        ];
        let mut macs = [None; 4];
        let devs = merge_devices(&xinput, &dsu, &mut macs);
        assert_eq!(devs.len(), 2);
        assert_eq!(devs[0].key, ControllerKey::Mac(A));
        assert_eq!(devs[0].state.lt, 10);
        assert_eq!(devs[0].rumble_slot, Some(0));
        assert_eq!(devs[1].key, ControllerKey::Mac(B));
        assert_eq!(devs[1].state.lt, 20);
        assert_eq!(devs[1].rumble_slot, Some(1));
        assert_eq!(devs[1].id(), "mac:bb0102030405");
        assert_eq!(devs[1].label(), "Pad 2 (DS4Windows UDP)");
        assert_eq!(macs, [Some(A), Some(B), None, None]);
        assert!(diagnose(&devs, true, false).is_empty());
    }

    #[test]
    fn a_pad_keeps_its_mac_id_through_a_dsu_silence_and_loses_it_when_unplugged() {
        let mut macs = [Some(A), None, None, None];
        let xinput = [Some(pad(GamepadSource::XInput, 7)), None, None, None];
        let devs = merge_devices(&xinput, &[], &mut macs);
        assert_eq!(devs[0].key, ControllerKey::Mac(A));
        assert_eq!(devs[0].state.source, GamepadSource::XInput);
        // Unplugged: the slot forgets the MAC, so an Xbox pad there next is a new pad.
        let none = [None; 4];
        assert!(merge_devices(&none, &[], &mut macs).is_empty());
        assert_eq!(macs[0], None);
        let devs = merge_devices(&xinput, &[], &mut macs);
        assert_eq!(devs[0].id(), "slot:0");
        assert_eq!(diagnose(&devs, false, false), vec![NO_UDP]);
    }

    #[test]
    fn udp_only_and_far_slots_are_listed_without_rumble() {
        let mut macs = [None; 4];
        let none = [None; 4];
        let dsu = [
            (2, [0; 6], pad(GamepadSource::Ds4Udp, 3)),
            (5, B, pad(GamepadSource::Ds4Udp, 4)),
            (6, [0; 6], pad(GamepadSource::Ds4Udp, 5)),
            (1, A, GamepadState::default()),
        ];
        let devs = merge_devices(&none, &dsu, &mut macs);
        assert_eq!(devs.len(), 3);
        assert_eq!(devs[0].key, ControllerKey::Slot(2));
        assert_eq!(devs[0].rumble_slot, None);
        assert_eq!(devs[1].key, ControllerKey::Mac(B));
        assert_eq!(devs[2].id(), "slot:6");
        assert_eq!(diagnose(&devs, true, false), vec![NO_RUMBLE]);
        assert_eq!(diagnose(&[], false, false), vec![NO_PAD]);
        assert_eq!(diagnose(&[], false, true), vec![DUALSENSE_ALONE]);
    }
}
