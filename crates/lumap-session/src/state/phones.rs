//! Editor state integration for remembered phones (`phones.json`) and undoable
//! 3-step **Walk the Room** calibration (surface nicknames & zone tags, room light
//! SafeMap/Wind-Down tuning, and speaker knock azimuth angles).

use super::Editor;
use lumap_control::web::phones::{
    InviteLifetime, IssuedInvite, KnownPhoneSummary, PendingPhoneSummary, PhoneStore, RolePin,
};
use lumap_control::web::roles::RemoteRole;
use lumap_control::web::room_walk::{
    build_room_sound_layout, wrap_signed_deg, RoomLightCalibration, RoomWalkAction,
    WalkSpeakerAngle,
};
use lumap_core::project::Project;
use lumap_core::room_sound::{
    active_speaker_setup, set_active_speaker_setup, CalibratedSpeaker, Layout, SpeakerSetup,
};
use lumap_core::undo::Command;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

const SURFACE_ZONES_EXTRA_KEY: &str = "surface_zones";

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn phone_stores() -> &'static Mutex<HashMap<u64, Arc<PhoneStore>>> {
    static STORES: OnceLock<Mutex<HashMap<u64, Arc<PhoneStore>>>> = OnceLock::new();
    STORES.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(in crate::state) fn drop_session(session_id: u64) {
    if let Ok(mut guard) = phone_stores().lock() {
        guard.remove(&session_id);
    }
}

type KnockCache = Mutex<HashMap<u64, (Option<String>, Option<usize>)>>;

fn last_knock_store() -> &'static KnockCache {
    static KNOCKS: OnceLock<KnockCache> = OnceLock::new();
    KNOCKS.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct SavedSpeakerProfiles {
    profiles: Vec<SpeakerSetup>,
}

fn speakers_path() -> Option<std::path::PathBuf> {
    crate::folders::config_dir_in(std::env::var_os("LUMAP_CONFIG_DIR"))
        .map(|dir| dir.join("speakers.toml"))
}

fn upsert_saved_speaker(path: &Path, mut setup: SpeakerSetup) {
    let mut book: SavedSpeakerProfiles = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| toml::from_str(&s).ok())
        .unwrap_or_default();
    setup.device_names = lumap_core::room_sound::canonical_devices(&setup.device_names);
    let sig = setup.device_names.join(" | ");
    if let Some(slot) = book.profiles.iter_mut().find(|p| {
        lumap_core::room_sound::canonical_devices(&p.device_names).join(" | ") == sig
            && p.topology == setup.topology
    }) {
        *slot = setup;
    } else if setup.device_names.is_empty() {
        let same_topo: Vec<usize> = book
            .profiles
            .iter()
            .enumerate()
            .filter(|(_, p)| p.topology == setup.topology)
            .map(|(i, _)| i)
            .collect();
        if let [only] = same_topo.as_slice() {
            setup
                .device_names
                .clone_from(&book.profiles[*only].device_names);
            book.profiles[*only] = setup;
        } else {
            book.profiles.push(setup);
        }
    } else {
        book.profiles.push(setup);
    }
    if let Ok(text) = toml::to_string_pretty(&book) {
        let _ = crate::settings::write_whole(path, &text);
    }
}

fn restore_saved_speakers(path: &Path, before_file: Option<&str>) {
    if let Some(text) = before_file {
        let _ = crate::settings::write_whole(path, text);
    } else {
        let _ = std::fs::remove_file(path);
    }
}

#[derive(Debug, Clone)]
struct SetWalkSpeakerSetup {
    before: Option<SpeakerSetup>,
    after: SpeakerSetup,
    path: Option<std::path::PathBuf>,
    before_file: Option<String>,
}

impl Command<Project> for SetWalkSpeakerSetup {
    fn apply(&self, _p: &mut Project) {
        set_active_speaker_setup(Some(self.after.clone()));
        if let Some(path) = &self.path {
            upsert_saved_speaker(path, self.after.clone());
        }
    }

    fn revert(&self, _p: &mut Project) {
        set_active_speaker_setup(self.before.clone());
        if let Some(path) = &self.path {
            restore_saved_speakers(path, self.before_file.as_deref());
        }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Editor {
    /// Returns this editor session's [`PhoneStore`], loading `phones.json` beside
    /// `settings.toml` on first access when available.
    #[must_use]
    pub fn phone_store(&self) -> Arc<PhoneStore> {
        let mut guard = phone_stores()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Arc::clone(guard.entry(self.session_id).or_insert_with(|| {
            let dir =
                crate::settings::settings_path().and_then(|p| p.parent().map(Path::to_path_buf));
            let store = match dir {
                Some(d) => PhoneStore::load_from_dir(&d),
                None => PhoneStore::new_in_memory(),
            };
            Arc::new(store)
        }))
    }

    /// Replaces this session's phone store handle (e.g. sharing the running `RemoteServer`'s store).
    pub fn set_phone_store(&mut self, store: Arc<PhoneStore>) {
        let mut guard = phone_stores()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        guard.insert(self.session_id, store);
        self.remote_dirty = true;
    }

    /// Loads `phones.json` from `dir` for this session (isolated path for tests).
    pub fn use_phone_store_dir(&mut self, dir: &Path) {
        let store = Arc::new(PhoneStore::load_from_dir(dir));
        self.set_phone_store(store);
    }

    /// Lists all active remembered phones.
    #[must_use]
    pub fn known_phones(&self) -> Vec<KnownPhoneSummary> {
        self.phone_store().list_phones(now_unix_secs())
    }

    /// Lists pending 2-digit Full/Show phone approval requests.
    #[must_use]
    pub fn pending_phones(&self) -> Vec<PendingPhoneSummary> {
        self.phone_store().list_pending(now_unix_secs())
    }

    /// The remembered phones and those waiting for **Allow**, under one look at the store and
    /// with nothing written to disk: what the editor shows each frame.
    #[must_use]
    pub fn phones_view(&self) -> (Vec<KnownPhoneSummary>, Vec<PendingPhoneSummary>) {
        self.phone_store().view(now_unix_secs())
    }

    /// Creates a new role-scoped phone invitation (`10 minutes` or `Until I close it`).
    pub fn create_phone_invite(
        &mut self,
        role: RemoteRole,
        lifetime: InviteLifetime,
    ) -> IssuedInvite {
        let inv = self
            .phone_store()
            .create_invite(role, lifetime, now_unix_secs());
        self.remote_dirty = true;
        inv
    }

    /// The invitations that still let phones in.
    #[must_use]
    pub fn open_phone_invites(&self) -> Vec<IssuedInvite> {
        self.phone_store().active_invites(now_unix_secs())
    }

    /// Closes an active phone invitation.
    pub fn close_phone_invite(&mut self, invite_id: &str) -> bool {
        let closed = self.phone_store().close_invite(invite_id);
        if closed {
            self.remote_dirty = true;
        }
        closed
    }

    /// Issues a single-use 10-minute 6-digit PIN scoped to `role`.
    pub fn issue_role_pin(&mut self, role: RemoteRole) -> RolePin {
        let pin = self.phone_store().issue_role_pin(role, now_unix_secs());
        self.remote_dirty = true;
        pin
    }

    /// Approves a pending 2-digit Full/Show phone request (**Allow**). The phone is in at
    /// once; `phones.json` is written on the store's writer thread, never on the frame.
    pub fn approve_pending_phone(&mut self, pending_id: &str) -> Result<KnownPhoneSummary, String> {
        let phone = self
            .phone_store()
            .approve_pending_from_computer(pending_id, now_unix_secs())
            .map_err(str::to_string)?;
        self.remote_dirty = true;
        Ok(phone)
    }

    /// Denies a pending Full/Show phone request.
    pub fn deny_pending_phone(&mut self, pending_id: &str) -> bool {
        let denied = self.phone_store().deny_pending(pending_id);
        if denied {
            self.remote_dirty = true;
        }
        denied
    }

    /// Renames a remembered phone.
    pub fn rename_known_phone(
        &mut self,
        phone_id: &str,
        new_name: &str,
    ) -> Result<KnownPhoneSummary, String> {
        let updated = self
            .phone_store()
            .rename_phone_from_computer(phone_id, new_name)
            .map_err(str::to_string)?;
        self.remote_dirty = true;
        Ok(updated)
    }

    /// Removes a single remembered phone and returns its id so its active stream drops. Its
    /// token fails and its stream ends at once; `phones.json` is written on the store's writer
    /// thread, never on the frame.
    pub fn remove_known_phone(&mut self, phone_id: &str) -> Option<String> {
        let removed = self.phone_store().remove_phone_from_computer(phone_id);
        if removed.is_some() {
            self.forget_gone_phones();
            self.remote_dirty = true;
        }
        removed
    }

    /// **Party's over**: revokes every remembered Guest and Game phone and makes the Guest and
    /// Game links new, so whoever came in by the QR codes is let in no more and their streams
    /// end, and empties the game's seats (all but the owner's) and its Crowd at once. Returns
    /// the revoked remembered phones' ids.
    pub fn party_over(&mut self) -> Vec<String> {
        let revoked = self.phone_store().party_over_from_computer(now_unix_secs());
        self.empty_seats_after_partys_over();
        // The QR codes' links are new even when no remembered phone went.
        self.remote_dirty = true;
        revoked
    }

    /// Says in the status line that `phones.json` could not be written, once per failure:
    /// the frame calls it, so a failed write is seen and not only logged.
    pub fn say_phone_save_trouble(&mut self) {
        let store = self.phone_store();
        if let Some(trouble) = store.take_save_trouble() {
            self.status = trouble;
        }
    }

    /// Waits up to `timeout` for every session's phone changes made at the computer to be in
    /// `phones.json` (lumap closing). Returns whether they all are.
    #[must_use]
    pub fn finish_phone_writes(timeout: std::time::Duration) -> bool {
        let stores: Vec<Arc<PhoneStore>> = phone_stores()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        let end = std::time::Instant::now() + timeout;
        stores
            .iter()
            .all(|s| s.finish_writes(end.saturating_duration_since(std::time::Instant::now())))
    }

    /// Returns the Walk-the-Room zone tag stored for `surface_id`, if any.
    #[must_use]
    pub fn surface_zone_tag(&self, surface_id: &str) -> Option<String> {
        self.project
            .extra
            .get(SURFACE_ZONES_EXTRA_KEY)
            .and_then(toml::Value::as_table)
            .and_then(|t| t.get(surface_id))
            .and_then(toml::Value::as_str)
            .map(str::to_string)
    }

    /// Step 1 of Walk the Room: undoably sets a surface's primary nickname and optional zone tag.
    pub fn apply_walk_surface_nickname(
        &mut self,
        surface_id: &str,
        nickname: &str,
        zone_tag: Option<&str>,
    ) -> Result<(), String> {
        if self.project.surface(surface_id).is_none() {
            return Err(format!("No surface {surface_id:?}."));
        }
        let clean_nick = nickname.trim().to_string();
        if clean_nick.is_empty() {
            return Err("Give a non-empty wall nickname.".into());
        }
        let clean_zone = zone_tag
            .map(str::trim)
            .filter(|z| !z.is_empty())
            .map(str::to_string);
        let sid = surface_id.to_string();
        let done = self.edit_even_live_named(
            true,
            Some(format!("Walk the Room: name {surface_id}")),
            move |p| {
                if let Some(surf) = p.surface_mut(&sid) {
                    let mut next = vec![clean_nick.clone()];
                    for existing in &surf.nicknames {
                        if !existing.eq_ignore_ascii_case(&clean_nick) {
                            next.push(existing.clone());
                        }
                    }
                    surf.nicknames = next;
                }
                if let Some(zone) = clean_zone {
                    let entry = p
                        .extra
                        .entry(SURFACE_ZONES_EXTRA_KEY.to_string())
                        .or_insert_with(|| toml::Value::Table(toml::Table::new()));
                    if let Some(tbl) = entry.as_table_mut() {
                        tbl.insert(sid, toml::Value::String(zone));
                    }
                }
            },
        );
        if !done {
            return Err("Cannot rename walls while a show is running.".into());
        }
        self.remote_dirty = true;
        Ok(())
    }

    /// Step 2 of Walk the Room: undoably applies measured/preset room light to `room_light`,
    /// `SafeMap` `companion.min_light`, and Evening Wind-Down `night_mode.max_luminance`.
    pub fn apply_walk_room_light(&mut self, cal: RoomLightCalibration) -> Result<(), String> {
        self.room_light = Some(lumap_sources::room_light::RoomLightReading::from_lux(
            cal.lux,
        ));
        let min_light = cal.safemap_min_light.clamp(0.05, 0.95);
        let max_luma = cal
            .night_max_luminance
            .clamp(lumap_core::night::MIN_LUMINANCE_CAP, 1.0);
        let done =
            self.edit_even_live_named(true, Some("Walk the Room: room light".into()), move |p| {
                p.companion.min_light = min_light;
                p.night_mode.max_luminance = max_luma;
            });
        if !done {
            return Err("Cannot update room light settings while a show is running.".into());
        }
        self.rebuild_companion_safe_map();
        self.remote_dirty = true;
        Ok(())
    }

    /// Step 3a of Walk the Room: triggers/records a speaker knock cue on the requested speaker.
    pub fn knock_walk_speaker(
        &mut self,
        speaker_id: Option<String>,
        channel_index: Option<usize>,
    ) -> Result<(Option<String>, Option<usize>), String> {
        if let Ok(mut guard) = last_knock_store().lock() {
            guard.insert(self.session_id, (speaker_id.clone(), channel_index));
        }
        let setup = active_speaker_setup().unwrap_or_default();
        let angle = speaker_id
            .as_deref()
            .and_then(|id| setup.speakers.iter().find(|s| s.id == id))
            .map_or(0.0, |s| setup.effective_angle(s));
        let clip = super::room_audio::synthesize_soundboard_sfx("door_knock");
        let _ =
            self.preview_spatial_sfx(&clip, Some(lumap_core::room_sound::Place::at(angle, 0.0)));
        Ok((speaker_id, channel_index))
    }

    /// Last speaker knock requested for this session (useful for UI feedback & tests).
    #[must_use]
    pub fn last_walk_knock(&self) -> Option<(Option<String>, Option<usize>)> {
        last_knock_store()
            .lock()
            .ok()
            .and_then(|g| g.get(&self.session_id).cloned())
    }

    /// Step 3b/3c of Walk the Room: undoably applies calibrated speaker azimuth angles to the
    /// active `room_sound::SpeakerSetup`, saves them to `speakers.toml`, and returns the resulting
    /// directional `Layout`.
    pub fn apply_walk_speaker_angles(
        &mut self,
        updates: &[WalkSpeakerAngle],
        bell_walk: bool,
    ) -> Result<Layout, String> {
        Ok(self.apply_walk_speaker_angles_in(updates, bell_walk, speakers_path()))
    }

    fn apply_walk_speaker_angles_in(
        &mut self,
        updates: &[WalkSpeakerAngle],
        bell_walk: bool,
        path: Option<std::path::PathBuf>,
    ) -> Layout {
        let before = active_speaker_setup();
        let mut after = before.clone().unwrap_or_default();
        for upd in updates {
            let angle = wrap_signed_deg(upd.angle_deg);
            if let Some(sp) = after.speakers.iter_mut().find(|s| s.id == upd.id) {
                sp.angle_deg = angle;
                sp.omitted = upd.omitted;
                if upd.heard.is_some() {
                    sp.heard = upd.heard;
                }
            } else {
                after.speakers.push(CalibratedSpeaker {
                    id: upd.id.clone(),
                    label: if upd.label.is_empty() {
                        upd.id.clone()
                    } else {
                        upd.label.clone()
                    },
                    device_name: String::new(),
                    channel_index: upd.channel_index,
                    is_lfe: upd.is_lfe,
                    angle_deg: angle,
                    level: 1.0,
                    omitted: upd.omitted,
                    heard: upd.heard,
                });
            }
        }
        after.calibrated = true;
        let directional = after.to_directional_layout().0;
        let layout = if directional.speakers.is_empty() {
            build_room_sound_layout(updates)
        } else {
            directional
        };
        let before_file = path
            .as_deref()
            .and_then(|p| std::fs::read_to_string(p).ok());
        self.history.push_named(
            &mut self.project,
            "Walk the Room: speakers",
            Box::new(SetWalkSpeakerSetup {
                before,
                after: after.clone(),
                path,
                before_file,
            }),
        );
        if bell_walk {
            let bell = super::room_audio::synthesize_soundboard_sfx("chime");
            for sp in &layout.speakers {
                let _ = self.preview_spatial_sfx(
                    &bell,
                    Some(lumap_core::room_sound::Place::at(sp.round_deg, 0.0)),
                );
            }
        }
        self.remote_dirty = true;
        layout
    }

    /// Executes a [`RoomWalkAction`] emitted by `/api/room-walk/*` undoably.
    pub fn apply_walk_action(&mut self, action: RoomWalkAction) -> Result<bool, String> {
        match action {
            RoomWalkAction::SetSurfaceNickname {
                surface_id,
                nickname,
                zone_tag,
            } => {
                self.apply_walk_surface_nickname(&surface_id, &nickname, zone_tag.as_deref())?;
                Ok(true)
            }
            RoomWalkAction::SampleRoomLight(cal) => {
                self.apply_walk_room_light(cal)?;
                Ok(true)
            }
            RoomWalkAction::KnockSpeaker {
                speaker_id,
                channel_index,
            } => {
                self.knock_walk_speaker(speaker_id, channel_index)?;
                Ok(false)
            }
            RoomWalkAction::SetSpeakerAngle {
                speaker_id,
                angle_deg,
                omitted,
                heard,
            } => {
                let existing = active_speaker_setup().unwrap_or_default();
                let cur = existing.speakers.iter().find(|s| s.id == speaker_id);
                let upd = WalkSpeakerAngle {
                    id: speaker_id,
                    label: cur.map_or_else(String::new, |s| s.label.clone()),
                    channel_index: cur.map_or(0, |s| s.channel_index),
                    is_lfe: cur.is_some_and(|s| s.is_lfe),
                    angle_deg,
                    omitted,
                    heard,
                };
                self.apply_walk_speaker_angles(&[upd], false)?;
                Ok(true)
            }
            RoomWalkAction::ApplySpeakerLayout {
                speakers,
                bell_walk,
            } => {
                self.apply_walk_speaker_angles(&speakers, bell_walk)?;
                Ok(true)
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;
    use lumap_core::room_sound::SpeakerTopology;

    #[test]
    fn phone_store_editor_methods_approve_rename_remove_and_party_over() {
        let dir = tempfile::tempdir().unwrap();
        let mut editor = Editor::new(demo_project(), None);
        editor.use_phone_store_dir(dir.path());

        let now = now_unix_secs();
        let show_inv = editor.create_phone_invite(RemoteRole::Show, InviteLifetime::UntilClosed);
        let guest_inv = editor.create_phone_invite(RemoteRole::Guest, InviteLifetime::TenMinutes);

        // Guest enters immediately.
        let guest_out = editor
            .phone_store()
            .redeem_invite(&guest_inv.code, Some("Guest Phone"), now, false)
            .unwrap();
        assert!(matches!(
            guest_out,
            lumap_control::web::phones::InviteOutcome::Granted { .. }
        ));

        // Show waits for Allow with 2-digit code.
        let show_out = editor
            .phone_store()
            .redeem_invite(&show_inv.code, None, now + 5, false)
            .unwrap();
        let pending_id = match show_out {
            lumap_control::web::phones::InviteOutcome::PendingApproval { pending, .. } => {
                assert_eq!(pending.code.len(), 2);
                pending.pending_id
            }
            lumap_control::web::phones::InviteOutcome::Granted { .. } => {
                panic!("Show must require Allow")
            }
        };
        assert_eq!(editor.pending_phones().len(), 1);
        assert_eq!(editor.known_phones().len(), 1);

        let approved = editor.approve_pending_phone(&pending_id).unwrap();
        assert_eq!(approved.role, RemoteRole::Show);
        assert_eq!(editor.known_phones().len(), 2);
        assert!(editor.pending_phones().is_empty());

        let renamed = editor
            .rename_known_phone(&approved.id, "Stage iPad")
            .unwrap();
        assert_eq!(renamed.name, "Stage iPad");

        // Party's over revokes Guest only.
        let revoked = editor.party_over();
        assert_eq!(revoked.len(), 1);
        let remaining = editor.known_phones();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, approved.id);
    }

    #[test]
    fn closing_right_after_remove_at_the_computer_leaves_the_file_without_that_phone() {
        let dir = tempfile::tempdir().unwrap();
        let mut editor = Editor::new(demo_project(), None);
        editor.use_phone_store_dir(dir.path());
        let inv = editor.create_phone_invite(RemoteRole::Room, InviteLifetime::UntilClosed);
        let lumap_control::web::phones::InviteOutcome::Granted { phone, token, .. } = editor
            .phone_store()
            .redeem_invite(&inv.code, Some("Kitchen"), now_unix_secs(), false)
            .unwrap()
        else {
            panic!("a Room invitation lets the phone in at once")
        };
        // The frame's Remove: the phone is gone at once.
        assert_eq!(editor.remove_known_phone(&phone.id), Some(phone.id.clone()));
        assert!(editor.phones_view().0.is_empty());
        // Closing lumap waits (bounded) for the file.
        assert!(Editor::finish_phone_writes(std::time::Duration::from_secs(
            10
        )));
        let disk = std::fs::read_to_string(dir.path().join("phones.json")).unwrap();
        assert!(!disk.contains(&phone.id), "{disk}");
        let again = PhoneStore::load_from_dir(dir.path());
        assert!(again.verify_token(&token, now_unix_secs()).is_none());
    }

    #[test]
    fn a_failed_write_of_the_phones_file_is_said_in_the_status_line() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"not a folder").unwrap();
        let mut editor = Editor::new(demo_project(), None);
        editor.use_phone_store_dir(&blocker.join("config"));
        let inv = editor.create_phone_invite(RemoteRole::Guest, InviteLifetime::UntilClosed);
        let lumap_control::web::phones::InviteOutcome::Granted { phone, .. } = editor
            .phone_store()
            .redeem_invite(&inv.code, None, now_unix_secs(), false)
            .unwrap()
        else {
            panic!("a Guest invitation lets the phone in at once")
        };
        editor.say_phone_save_trouble();
        editor.status.clear();
        editor.remove_known_phone(&phone.id);
        assert!(editor
            .phone_store()
            .finish_writes(std::time::Duration::from_secs(10)));
        editor.say_phone_save_trouble();
        assert!(
            editor.status.contains("could not save its list of phones"),
            "{}",
            editor.status
        );
    }

    /// `GET path` on the editor's own phone remote with `headers`; the status code.
    fn remote_get(e: &Editor, path: &str, headers: &str) -> u16 {
        use std::io::{Read, Write};
        let port = e.remote.as_ref().unwrap().addr().port();
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            s,
            "GET {path} HTTP/1.1\r\nHost: x\r\n{headers}Connection: close\r\n\r\n"
        )
        .unwrap();
        let mut resp = String::new();
        s.read_to_string(&mut resp).unwrap();
        resp.split_whitespace().nth(1).unwrap().parse().unwrap()
    }

    #[test]
    fn partys_over_ends_the_phones_that_came_by_the_guest_and_game_qr_codes() {
        use std::io::{Read, Write};
        let dir = tempfile::tempdir().unwrap();
        let mut e = Editor::new(demo_project(), None);
        // A store of its own: never the phones remembered on this machine.
        e.use_phone_store_dir(dir.path());
        e.start_ephemeral_remote();
        let token_in = |url: String| url.split("token=").nth(1).unwrap()[..32].to_string();
        let guest = token_in(e.remote_role_url(RemoteRole::Guest).unwrap());
        let game = token_in(e.remote_role_url(RemoteRole::Game).unwrap());
        let room_url = e.remote_role_url(RemoteRole::Room).unwrap();
        let full_url = e.remote_url().unwrap();
        let cookie = |t: &str| format!("Cookie: lumap_session={t}\r\n");
        assert_eq!(remote_get(&e, "/api/state", &cookie(&guest)), 200);
        assert_eq!(remote_get(&e, "/api/state", &cookie(&game)), 200);

        // A guest from the QR code keeps its event stream open.
        let port = e.remote.as_ref().unwrap().addr().port();
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(10)))
            .unwrap();
        write!(
            stream,
            "GET /api/v1/events HTTP/1.1\r\nHost: x\r\nAccept: text/event-stream\r\n{}Connection: close\r\n\r\n",
            cookie(&guest)
        )
        .unwrap();
        let mut seen = String::new();
        let mut buf = [0u8; 4096];
        while !seen.contains("event: state") {
            let n = stream.read(&mut buf).unwrap();
            assert!(n > 0, "the stream ended before its state: {seen}");
            seen.push_str(&String::from_utf8_lossy(&buf[..n]));
        }

        // The owner's button: no remembered phone, and still everybody from the QR codes goes.
        assert!(e.party_over().is_empty());
        while !seen.contains("event: bye") {
            let n = stream.read(&mut buf).unwrap();
            assert!(n > 0, "the stream ended without a bye: {seen}");
            seen.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
        assert!(seen.contains("revoked"), "{seen}");
        assert_eq!(remote_get(&e, "/api/state", &cookie(&guest)), 401);
        assert_eq!(remote_get(&e, "/api/state", &cookie(&game)), 401);

        // The QR codes now carry new links, which work; the owner's and the room's are kept.
        let new_guest = token_in(e.remote_role_url(RemoteRole::Guest).unwrap());
        let new_game = token_in(e.remote_role_url(RemoteRole::Game).unwrap());
        assert_ne!(new_guest, guest);
        assert_ne!(new_game, game);
        assert_eq!(remote_get(&e, "/api/state", &cookie(&new_guest)), 200);
        assert_eq!(remote_get(&e, "/api/state", &cookie(&new_game)), 200);
        assert_eq!(e.remote_role_url(RemoteRole::Room).unwrap(), room_url);
        assert_eq!(e.remote_url().unwrap(), full_url);
    }

    #[test]
    fn walk_the_room_nicknames_lighting_and_speakers_are_undoable() {
        let mut editor = Editor::new(demo_project(), None);
        let sid = editor.project.surfaces[0].id.clone();

        // Step 1: surface nickname & zone tag
        editor
            .apply_walk_surface_nickname(&sid, "bed wall", Some("bed"))
            .unwrap();
        assert_eq!(
            editor.project.surface(&sid).unwrap().nicknames[0],
            "bed wall"
        );
        assert_eq!(editor.surface_zone_tag(&sid).as_deref(), Some("bed"));
        assert!(editor.undo());
        assert!(editor.project.surface(&sid).unwrap().nicknames.is_empty());
        assert_eq!(editor.surface_zone_tag(&sid), None);

        // Step 2: lighting SafeMap & Evening Wind-Down
        let prev_min_light = editor.project.companion.min_light;
        let prev_max_luma = editor.project.night_mode.max_luminance;
        let cal = lumap_control::web::room_walk::LightPreset::PitchDark.calibration();
        editor.apply_walk_room_light(cal).unwrap();
        assert!((editor.project.companion.min_light - 0.20).abs() < 1e-5);
        assert!((editor.project.night_mode.max_luminance - 0.25).abs() < 1e-5);
        assert!(editor.room_light.is_some());
        assert!(editor.undo());
        assert!((editor.project.companion.min_light - prev_min_light).abs() < 1e-5);
        assert!((editor.project.night_mode.max_luminance - prev_max_luma).abs() < 1e-5);

        // Step 3: speaker angles
        set_active_speaker_setup(Some(SpeakerSetup::from_topology(SpeakerTopology::Stereo)));
        let layout = editor
            .apply_walk_speaker_angles(
                &[
                    WalkSpeakerAngle {
                        id: "FL".into(),
                        label: "Front left".into(),
                        channel_index: 0,
                        is_lfe: false,
                        angle_deg: -42.0,
                        omitted: false,
                        heard: Some(true),
                    },
                    WalkSpeakerAngle {
                        id: "FR".into(),
                        label: "Front right".into(),
                        channel_index: 1,
                        is_lfe: false,
                        angle_deg: 44.0,
                        omitted: false,
                        heard: Some(true),
                    },
                ],
                false,
            )
            .unwrap();
        assert_eq!(layout.speakers[0].round_deg, -42.0);
        assert_eq!(layout.speakers[1].round_deg, 44.0);
        assert!(editor.undo());
        let reverted = active_speaker_setup().unwrap();
        assert_eq!(reverted.speakers[0].angle_deg, -30.0);
        set_active_speaker_setup(None);
    }

    #[test]
    fn walk_speaker_angles_persist_to_speakers_toml_and_undo_restores_previous_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("speakers.toml");
        let first = SpeakerSetup::from_topology(SpeakerTopology::Stereo);
        let mut second = first.clone();
        second.speakers[0].angle_deg = -45.0;
        let mut third = second.clone();
        third.speakers[0].angle_deg = -60.0;

        let mut p = demo_project();
        let cmd1 = SetWalkSpeakerSetup {
            before: Some(first.clone()),
            after: second.clone(),
            path: Some(path.clone()),
            before_file: None,
        };
        cmd1.apply(&mut p);
        let saved: SavedSpeakerProfiles =
            toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved.profiles.len(), 1);
        assert_eq!(saved.profiles[0].speakers[0].angle_deg, -45.0);

        let before_second = std::fs::read_to_string(&path).ok();
        let cmd2 = SetWalkSpeakerSetup {
            before: Some(second.clone()),
            after: third,
            path: Some(path.clone()),
            before_file: before_second,
        };
        cmd2.apply(&mut p);
        let saved2: SavedSpeakerProfiles =
            toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved2.profiles[0].speakers[0].angle_deg, -60.0);

        // Undo second write restores the earlier saved angle (-45.0).
        cmd2.revert(&mut p);
        let undone: SavedSpeakerProfiles =
            toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(undone.profiles[0].speakers[0].angle_deg, -45.0);

        // Undo first write removes the newly created speakers.toml.
        cmd1.revert(&mut p);
        assert!(!path.exists());

        // Real Editor::apply_walk_speaker_angles_in writes speakers.toml and preserves saved
        // device names when the incoming walk setup has empty device_names.
        let mut saved_dev = first.clone();
        saved_dev.device_names = vec!["HDMI AVR".into()];
        upsert_saved_speaker(&path, saved_dev.clone());
        set_active_speaker_setup(Some(first.clone()));
        let mut ed = Editor::new(demo_project(), None);
        let _ = ed.apply_walk_speaker_angles_in(
            &[WalkSpeakerAngle {
                id: "FL".into(),
                label: "Front left".into(),
                channel_index: 0,
                is_lfe: false,
                angle_deg: -52.0,
                omitted: false,
                heard: Some(true),
            }],
            false,
            Some(path.clone()),
        );
        let after_walk: SavedSpeakerProfiles =
            toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(after_walk.profiles.len(), 1);
        assert_eq!(after_walk.profiles[0].device_names, vec!["HDMI AVR"]);
        assert_eq!(after_walk.profiles[0].speakers[0].angle_deg, -52.0);
        assert!(ed.undo());
        let after_undo: SavedSpeakerProfiles =
            toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(after_undo.profiles[0].speakers[0].angle_deg, -30.0);
        set_active_speaker_setup(None);
    }
}
