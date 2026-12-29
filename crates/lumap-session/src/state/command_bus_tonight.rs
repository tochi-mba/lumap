//! Companion rights enforcement and *Undo what it did tonight* ledger on [`CommandBus`].
//!
//! Keeps every companion change made this evening (across messages, runs, and entry roads),
//! marks each step with the evening it belongs to, lists them in plain words
//! (`"Put the globe on the shelf, 21:14, asked from a phone"`), and undoes ticked lines newest
//! first by making the opposite change rather than rolling back the owner's own work.

use super::CommandBus;
use crate::assistant_undo::revert_value;
use crate::state::companion_rights::Verdict;
use crate::state::companion_tell::TellFrom;
use crate::state::copilot_card::YesFrom;
use crate::state::Editor;
use lumap_core::command::{Actor, Command, CommandEnvelope, CommandMeta, CommandOutcome};
use lumap_core::companion::ambient::piece_in_words;
use lumap_core::companion::rights::{
    command_right_with, CompanionAsker, CompanionRight, RightContext,
};
use lumap_core::companion::{CompanionCard, CompanionMood};
use lumap_core::params::ParamAddress;
use lumap_core::project::Project;
use lumap_core::undo::{evening_key, format_local_hm};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// How many of tonight's lines keep what undoing them needs; older ones are let go.
pub const TONIGHT_UNDOABLE: usize = 200;

/// How many of tonight's lines are listed at all; older ones are dropped from the list.
pub const TONIGHT_LINES: usize = 1_000;

/// How a single companion change from tonight is reversed without rolling back owner edits.
#[derive(Debug, Clone)]
pub enum TonightRevert {
    /// Revert a `Project` delta via three-way JSON merge, keeping any later owner edits.
    Project {
        /// Project snapshot immediately before this companion action.
        before: Arc<Project>,
        /// Project snapshot immediately after this companion action.
        after: Arc<Project>,
    },
    /// Revert a companion runtime target position change if not moved afterwards.
    Move {
        /// Previous normalized target `[x, y]`.
        before_target: [f32; 2],
        /// Normalized target `[x, y]` set by this command.
        after_target: [f32; 2],
    },
    /// Revert a companion runtime mood change if not changed afterwards.
    Mood {
        /// Previous mood.
        before: CompanionMood,
        /// Mood set by this command.
        after: CompanionMood,
    },
    /// Revert a companion card change if not replaced afterwards.
    Card {
        /// Previous card.
        before: Option<CompanionCard>,
        /// Card set by this command.
        after: Option<CompanionCard>,
    },
    /// Revert quiet mode back to audible when the companion was not already quiet.
    Quiet {
        /// Whether quiet mode was already active before this command.
        before_quiet: bool,
    },
    /// Nothing is kept to reverse this step: it was already undone, or it is older than the
    /// newest `TONIGHT_UNDOABLE` lines and its copies of the show were let go to keep memory
    /// bounded. Undo never touches it, so it can never undo the wrong thing.
    LetGo,
}

/// One action the companion performed this evening, shown in *Undo what it did tonight*.
#[derive(Debug, Clone)]
pub struct TonightEntry {
    /// Monotonic entry id within this session.
    pub id: u64,
    /// Optional mark id on [`lumap_core::undo::History`].
    pub history_mark_id: Option<u64>,
    /// Optional linked `TellTurn::id` when mirrored from `CompanionTell`.
    pub tell_turn_id: Option<u64>,
    /// Evening bucket key (`lumap_core::undo::evening_key`).
    pub evening: i64,
    /// Local wall-clock time (`"HH:MM"`).
    pub time_hm: String,
    /// Plain-English attribution (`"asked from a phone"`, `"asked in lumap"`, ...).
    pub asked_by: String,
    /// Plain-English summary of what it did (`"Put the globe on the shelf"`).
    pub summary: String,
    /// Whether the tick box beside this line is checked for *Undo what it did tonight*.
    pub ticked: bool,
    /// True once processed by *Undo what it did tonight*.
    pub undone: bool,
    /// Plain-English names of pieces/settings kept because the owner edited them afterwards.
    pub kept_names: Vec<String>,
    /// Opposite-change data for reverting this step.
    pub revert: TonightRevert,
}

impl TonightEntry {
    /// Formats this entry in words: `"<summary>, <HH:MM>, <asked_by>"`.
    #[must_use]
    pub fn in_words(&self) -> String {
        format!("{}, {}, {}", self.summary, self.time_hm, self.asked_by)
    }

    /// True when this line is still listed but too old to undo (see [`TonightRevert::LetGo`]).
    #[must_use]
    pub fn too_old(&self) -> bool {
        !self.undone && matches!(self.revert, TonightRevert::LetGo)
    }
}

/// Summary returned by [`Editor::undo_what_companion_did_tonight`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TonightUndoReport {
    /// Number of companion actions reverted.
    pub reverted: usize,
    /// Plain-English names of pieces or settings left alone because the owner changed them since.
    pub kept: Vec<String>,
    /// Plain-English status line describing what happened.
    pub message: String,
    /// Lines from this evening left alone because they are too old to undo here.
    #[serde(default)]
    pub too_old: usize,
}

fn too_old_note(too_old: usize) -> String {
    if too_old == 0 {
        String::new()
    } else {
        format!(
            " Left {} alone: too old to undo.",
            lumap_core::words::count(too_old, "older line")
        )
    }
}

/// Snapshot of companion runtime values captured before executing a bus command.
pub(super) struct RuntimeSnap {
    pub(super) target: [f32; 2],
    pub(super) mood: CompanionMood,
    pub(super) card: Option<CompanionCard>,
    pub(super) quiet: bool,
}

/// What a companion command needs from before it ran to be undone tonight: a copy of the
/// whole show, the undo history's length and the companion's own runtime values.
pub(super) struct CompanionBefore {
    project: Arc<Project>,
    undo_len: usize,
    snap: RuntimeSnap,
}

pub(super) fn capitalize_first(s: &str) -> String {
    let trimmed = s.trim();
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    format!("{}{}", first.to_uppercase(), chars.as_str())
}

fn asker_from_tell_from(from: TellFrom) -> CompanionAsker {
    match from {
        TellFrom::Lumap => CompanionAsker::Owner,
        TellFrom::Speech => CompanionAsker::Voice,
        TellFrom::Phone => CompanionAsker::Phone,
    }
}

/// Converts a raw JSON diff path from `assistant_undo` into plain English.
#[must_use]
pub fn friendly_kept_name(path: &str, project: &Project) -> String {
    if let Some(rest) = path.strip_prefix("ambient.pieces[") {
        if let Some((piece_id, _)) = rest.split_once(']') {
            if let Some(piece) = project.ambient.piece(piece_id) {
                let shows = piece_in_words(project, piece);
                let place = project
                    .surface(&piece.surface)
                    .and_then(|s| s.nicknames.first())
                    .map_or(piece.surface.as_str(), String::as_str);
                return if shows.is_empty() {
                    format!("{piece_id} on {place}")
                } else {
                    format!("{shows} on {place}")
                };
            }
            return piece_id.to_string();
        }
    }
    if let Some(rest) = path.strip_prefix("surfaces[") {
        if let Some((sid, tail)) = rest.split_once(']') {
            let field = tail.trim_start_matches('.');
            return if field.is_empty() {
                sid.to_string()
            } else {
                format!("{sid} ({field})")
            };
        }
    }
    match path {
        "ambient.level" => "ambient brightness".into(),
        "ambient.sound_level" | "ambient.sound" => "ambient sound".into(),
        "master" => "master brightness".into(),
        other => other.replace('_', " "),
    }
}

impl CommandBus {
    /// Grants one-shot owner approval for `command_id` on the next `Actor::Companion` dispatch,
    /// with where the yes was given.
    pub(super) fn grant_approval_once(&mut self, command_id: &str, from: YesFrom) {
        self.approved_once = Some((command_id.to_string(), from));
    }

    /// Where the waiting yes for `command_id` was given, if one is waiting.
    pub(super) fn approval_for(&self, command_id: &str) -> Option<YesFrom> {
        self.approved_once
            .as_ref()
            .filter(|(id, _)| id == command_id)
            .map(|(_, from)| *from)
    }

    pub(super) fn consume_approval(&mut self, command_id: &str) -> bool {
        if self.approval_for(command_id).is_some() {
            self.approved_once = None;
            return true;
        }
        false
    }

    /// Adds a line, keeping the list to this one evening and its memory bounded: other evenings'
    /// lines are dropped (undo only ever reaches the current evening), undone lines and lines
    /// older than the newest `TONIGHT_UNDOABLE` let go of their copies of the show, and only
    /// the newest `TONIGHT_LINES` are kept at all.
    pub(super) fn push_tonight(&mut self, entry: TonightEntry) -> u64 {
        let id = entry.id;
        let evening = entry.evening;
        self.tonight.retain(|e| e.evening == evening);
        self.tonight.push(entry);
        let mut undoable = 0usize;
        for e in self.tonight.iter_mut().rev() {
            if matches!(e.revert, TonightRevert::LetGo) {
                continue;
            }
            if !e.undone && undoable < TONIGHT_UNDOABLE {
                undoable += 1;
                continue;
            }
            e.revert = TonightRevert::LetGo;
            e.ticked = false;
        }
        let extra = self.tonight.len().saturating_sub(TONIGHT_LINES);
        self.tonight.drain(..extra);
        id
    }

    pub(super) fn alloc_tonight_id(&mut self) -> u64 {
        self.next_tonight_id = self.next_tonight_id.saturating_add(1);
        self.next_tonight_id
    }
}

impl Editor {
    /// Current local Unix seconds used to stamp tonight's companion actions.
    #[must_use]
    pub fn current_local_unix_secs(&self) -> i64 {
        if let Some(secs) = self.bus.clock_override_local_secs {
            return secs;
        }
        if let Some(secs) = self.fixed_clock_secs {
            let midnight = lumap_sources::timepiece::FIXED_DATE_UNIX.div_euclid(86_400) * 86_400;
            return midnight + secs.round() as i64;
        }
        let utc = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let offset =
            lumap_sources::live_input::localtime::zone().map_or(0, |z| i64::from(z.offset_at(utc)));
        utc + offset
    }

    /// Current evening bucket key (`lumap_core::undo::evening_key`).
    #[must_use]
    pub fn current_evening(&self) -> i64 {
        evening_key(self.current_local_unix_secs())
    }

    /// Dispatches a command after the owner explicitly confirmed an `AsksFirst` prompt, the yes
    /// given `from` the computer or elsewhere (only a yes at the computer opens lumap's own
    /// controls to the companion: `scope_allows`).
    pub fn dispatch_approved(
        &mut self,
        env: CommandEnvelope,
        now: f64,
        from: YesFrom,
    ) -> Result<CommandOutcome, String> {
        let id = env.command.meta().id.to_string();
        self.bus.grant_approval_once(&id, from);
        let res = self.dispatch(env, now);
        self.bus.approved_once = None;
        res
    }

    /// Whether `env`'s actor may invoke a command of `meta`'s scope. Beyond
    /// [`Actor::allows_scope`], which never lets the companion use lumap's own controls, a
    /// companion command the rights table asks first about passes for that one command only:
    /// when the owner's yes for it, given at the computer, is waiting
    /// ([`Self::dispatch_approved`], taken once by the rights check that follows), or when it is
    /// only tried (a dry run, which changes nothing, so its question can be shown). A yes from a
    /// phone or a voice never opens one of lumap's own controls; a guest's phone never passes;
    /// a never stays a never.
    pub(super) fn scope_allows(&self, env: &CommandEnvelope, meta: &CommandMeta) -> bool {
        if env.actor.allows_scope(meta.auth_scope) {
            return true;
        }
        let Actor::Companion(asker) = env.actor else {
            return false;
        };
        if asker.is_guest() {
            return false;
        }
        let ctx = self.companion_right_context(&env.command);
        let creates_thing = matches!(
            env.command,
            Command::AddSurface { .. } | Command::StoreCue { .. } | Command::MapRoom { .. }
        );
        let unapproved_creation = creates_thing && self.bus.approval_for(meta.id).is_none();
        command_right_with(&env.command, &ctx) == CompanionRight::AsksFirst
            && (env.dry_run
                || unapproved_creation
                || self.bus.approval_for(meta.id) == Some(YesFrom::Computer))
    }

    /// The room signals the rights table needs for `cmd`. A bus command runs on this computer
    /// and costs nothing, so `estimated_cost_cents` is 0 here; what spends money (a Claude run)
    /// is weighed where it starts (`Editor::companion_may_spend`).
    pub(crate) fn companion_right_context(&self, cmd: &Command) -> RightContext {
        let target_is_person = match cmd {
            Command::SetParam { address, .. } => {
                let low = address.to_ascii_lowercase();
                low.contains("person") || low.contains("spotlight")
            }
            _ => false,
        };
        // A sound change is judged against the value its own address holds now, never another
        // one's: the ambient sound level says nothing about how loud the music is.
        let level_now = match cmd {
            Command::SetParam { address, .. } => ParamAddress::parse(address.trim())
                .ok()
                .and_then(|a| self.project.get_param(&a))
                .and_then(|v| v.as_f64()),
            _ => None,
        };
        RightContext {
            level_now,
            target_is_person,
            estimated_cost_cents: 0,
        }
    }

    pub(super) fn check_companion_dispatch_rights(
        &mut self,
        env: &CommandEnvelope,
        meta_id: &str,
        meta_says: &str,
        now: f64,
    ) -> Result<(), String> {
        let Actor::Companion(asker) = env.actor else {
            return Ok(());
        };
        let ctx = self.companion_right_context(&env.command);
        let right = command_right_with(&env.command, &ctx);
        // Approval is only taken (consumed) for a command that needs it.
        let approved = right == CompanionRight::AsksFirst
            && !env.dry_run
            && !asker.is_guest()
            && self.bus.consume_approval(meta_id);
        let creates_thing = matches!(
            env.command,
            Command::AddSurface { .. } | Command::StoreCue { .. } | Command::MapRoom { .. }
        );
        if creates_thing && !approved && !self.project.companion.allow_make_things {
            return Err(
                "Turn on Make things in Meet your companion before I create new things.".into(),
            );
        }
        match self.companion_verdict(
            asker,
            env.batch_id.as_deref(),
            right,
            meta_says,
            now,
            approved,
            env.dry_run,
            true,
        ) {
            Verdict::Go => Ok(()),
            Verdict::NeedsYes => Err(format!("Needs your OK first: {meta_says}.")),
            Verdict::Refused(why) => Err(why),
        }
    }

    /// Copies what a companion command will need to be undone tonight, counting the copy of
    /// the show (`CommandBus::show_copies`).
    pub(super) fn companion_before(&mut self) -> CompanionBefore {
        self.bus.show_copies = self.bus.show_copies.saturating_add(1);
        CompanionBefore {
            project: Arc::new(self.project.clone()),
            undo_len: self.history.undo_len(),
            snap: RuntimeSnap {
                target: self.companion.target,
                mood: self.companion.mood,
                card: self.companion.card.clone(),
                quiet: self.companion.tell.is_quiet(),
            },
        }
    }

    #[allow(clippy::float_cmp)]
    pub(super) fn record_companion_dispatch_tonight(
        &mut self,
        env: &CommandEnvelope,
        meta_says: &str,
        out_msg: Option<&str>,
        before: CompanionBefore,
    ) {
        let Actor::Companion(asker) = env.actor else {
            return;
        };
        // Going live is never the companion's (the rights table), so a try that going live puts
        // back (`rule_tries.rs`) is never recorded here as its doing.
        let CompanionBefore {
            project: before_proj,
            undo_len: before_undo_len,
            snap,
        } = before;
        let summary = match &env.command {
            Command::AmbientAddPiece { .. }
            | Command::AmbientRemovePiece { .. }
            | Command::AmbientReplacePiece { .. }
            | Command::AmbientMovePiece { .. }
            | Command::AmbientSetPiece { .. } => {
                out_msg.map_or_else(|| capitalize_first(meta_says), capitalize_first)
            }
            _ => capitalize_first(meta_says),
        };
        // The undo history is asked first: it is cheap, and the whole show is compared only
        // when it says nothing.
        let revert = if self.history.undo_len() > before_undo_len || self.project != *before_proj {
            TonightRevert::Project {
                before: before_proj,
                after: Arc::new(self.project.clone()),
            }
        } else if matches!(env.command, Command::CompanionMove { .. })
            && self.companion.target != snap.target
        {
            TonightRevert::Move {
                before_target: snap.target,
                after_target: self.companion.target,
            }
        } else if matches!(env.command, Command::CompanionMood { .. })
            && self.companion.mood != snap.mood
        {
            TonightRevert::Mood {
                before: snap.mood,
                after: self.companion.mood,
            }
        } else if matches!(env.command, Command::CompanionCard { .. })
            && self.companion.card != snap.card
        {
            TonightRevert::Card {
                before: snap.card,
                after: self.companion.card.clone(),
            }
        } else if matches!(env.command, Command::CompanionQuiet { .. })
            && self.companion.tell.is_quiet() != snap.quiet
        {
            TonightRevert::Quiet {
                before_quiet: snap.quiet,
            }
        } else {
            return;
        };

        let local_secs = self.current_local_unix_secs();
        let evening = evening_key(local_secs);
        let time_hm = format_local_hm(local_secs);
        let asked_by = asker.asked_in_words().to_string();
        let history_mark_id = if self.history.undo_len() > before_undo_len {
            self.history.name_top(summary.clone());
            self.history.mark_top(evening, &time_hm, &asked_by)
        } else {
            None
        };
        let id = self.bus.alloc_tonight_id();
        self.bus.push_tonight(TonightEntry {
            id,
            history_mark_id,
            tell_turn_id: None,
            evening,
            time_hm,
            asked_by,
            summary,
            ticked: true,
            undone: false,
            kept_names: Vec::new(),
            revert,
        });
    }

    /// Appends an already-applied `Project` edit into the *Undo what it did tonight* ledger
    /// (used by multi-run Co-Pilot companion helpers so earlier runs are never lost).
    pub fn record_tonight_project_edit(
        &mut self,
        summary: impl Into<String>,
        asker: CompanionAsker,
        before: Arc<Project>,
        after: Arc<Project>,
        history_mark_id: Option<u64>,
    ) -> u64 {
        let local_secs = self.current_local_unix_secs();
        let evening = evening_key(local_secs);
        let time_hm = format_local_hm(local_secs);
        let id = self.bus.alloc_tonight_id();
        self.bus.push_tonight(TonightEntry {
            id,
            history_mark_id,
            tell_turn_id: None,
            evening,
            time_hm,
            asked_by: asker.asked_in_words().to_string(),
            summary: capitalize_first(&summary.into()),
            ticked: true,
            undone: false,
            kept_names: Vec::new(),
            revert: TonightRevert::Project { before, after },
        })
    }

    /// Pulls any unrecorded undoable `CompanionTell` turns into `bus.tonight` using
    /// non-destructive `before`/`after` extraction from the history stack.
    pub fn sync_companion_tell_tonight(&mut self) {
        let turns: Vec<_> = self
            .companion
            .tell
            .turns
            .iter()
            .filter(|t| t.can_undo && !t.undone)
            .cloned()
            .collect();
        let local_secs = self.current_local_unix_secs();
        let evening = evening_key(local_secs);
        let time_hm = format_local_hm(local_secs);

        for turn in turns {
            if self.bus.synced_tell_turns.contains(&turn.id) {
                continue;
            }
            let Some(idx) = turn.undo_before_len else {
                continue;
            };
            let Some(cmd) = self.history.command_at(idx) else {
                continue;
            };
            let mut before = self.project.clone();
            cmd.revert(&mut before);
            let mut after = self.project.clone();
            cmd.apply(&mut after);
            let asker = turn
                .asker
                .unwrap_or_else(|| asker_from_tell_from(turn.from));
            let summary = capitalize_first(
                turn.undo_label
                    .as_deref()
                    .unwrap_or(&turn.text)
                    .trim_start_matches("Companion:")
                    .trim(),
            );
            let id = self.bus.alloc_tonight_id();
            self.bus.synced_tell_turns.insert(turn.id);
            self.bus.push_tonight(TonightEntry {
                id,
                history_mark_id: None,
                tell_turn_id: Some(turn.id),
                evening,
                time_hm: time_hm.clone(),
                asked_by: asker.asked_in_words().to_string(),
                summary,
                ticked: true,
                undone: false,
                kept_names: Vec::new(),
                revert: TonightRevert::Project {
                    before: Arc::new(before),
                    after: Arc::new(after),
                },
            });
        }
    }

    /// Tonight's companion actions for the current evening, newest first.
    pub fn tonight_entries_newest_first(&mut self) -> Vec<TonightEntry> {
        self.sync_companion_tell_tonight();
        let evening = self.current_evening();
        self.bus
            .tonight
            .iter()
            .rev()
            .filter(|e| e.evening == evening)
            .cloned()
            .collect()
    }

    /// Toggles the tick box beside one entry in *Undo what it did tonight*.
    pub fn set_tonight_entry_ticked(&mut self, id: u64, ticked: bool) {
        if let Some(e) = self
            .bus
            .tonight
            .iter_mut()
            .find(|e| e.id == id && !e.undone && !e.too_old())
        {
            e.ticked = ticked;
        }
    }

    /// Number of active (not yet undone, ticked) companion actions from tonight.
    pub fn tonight_active_count(&mut self) -> usize {
        self.sync_companion_tell_tonight();
        let evening = self.current_evening();
        self.bus
            .tonight
            .iter()
            .filter(|e| e.evening == evening && e.ticked && !e.undone)
            .count()
    }

    /// Reverses every ticked companion action from the current evening newest first, keeping any
    /// later owner edits intact and naming any pieces left alone.
    pub fn undo_what_companion_did_tonight(&mut self) -> TonightUndoReport {
        self.sync_companion_tell_tonight();
        let evening = self.current_evening();
        self.undo_tonight_for_evening(evening)
    }

    /// Reverses every ticked companion action belonging to `evening` newest first, never rolling
    /// back owner edits made in between.
    #[allow(clippy::too_many_lines)]
    pub fn undo_tonight_for_evening(&mut self, evening: i64) -> TonightUndoReport {
        if self.show_mode {
            let msg = "Leave show mode to undo.".to_string();
            self.status.clone_from(&msg);
            return TonightUndoReport {
                reverted: 0,
                kept: Vec::new(),
                message: msg,
                too_old: 0,
            };
        }
        let too_old = self
            .bus
            .tonight
            .iter()
            .filter(|e| e.evening == evening && e.too_old())
            .count();
        let target_indices: Vec<usize> = self
            .bus
            .tonight
            .iter()
            .enumerate()
            .filter(|(_, e)| e.evening == evening && e.ticked && !e.undone && !e.too_old())
            .map(|(i, _)| i)
            .collect();
        if target_indices.is_empty() {
            return TonightUndoReport {
                reverted: 0,
                kept: Vec::new(),
                message: format!(
                    "Nothing ticked to undo from tonight.{}",
                    too_old_note(too_old)
                ),
                too_old,
            };
        }

        let mut cur_val = match serde_json::to_value(&self.project) {
            Ok(v) => v,
            Err(e) => {
                let msg = format!("Could not read the show: {e}");
                self.status.clone_from(&msg);
                return TonightUndoReport {
                    reverted: 0,
                    kept: Vec::new(),
                    message: msg,
                    too_old,
                };
            }
        };

        let before_snapshot = self.project.clone();
        let mut reverted = 0usize;
        let mut kept_all = Vec::new();
        let mut project_changed = false;

        'entries: for idx in target_indices.into_iter().rev() {
            let entry = self.bus.tonight[idx].clone();
            let mut step_kept = Vec::new();
            let step_reverted = match &entry.revert {
                TonightRevert::Project { before, after } => 'project: {
                    // Keep an owner-edited addition together with its backing source.
                    // An empty ambient scene is omitted from the serialized project.
                    let edited_addition = after.ambient.pieces.iter().find(|piece| {
                        before.ambient.piece(&piece.id).is_none()
                            && before_snapshot
                                .ambient
                                .piece(&piece.id)
                                .is_some_and(|current| current != *piece)
                    });
                    if let Some(piece) = edited_addition {
                        step_kept.push(piece.id.clone());
                        break 'project false;
                    }
                    let (Ok(b_val), Ok(a_val)) = (
                        serde_json::to_value(before.as_ref()),
                        serde_json::to_value(after.as_ref()),
                    ) else {
                        continue 'entries;
                    };
                    let was = cur_val.clone();
                    let mut raw_kept = Vec::new();
                    revert_value(&b_val, &a_val, &mut cur_val, "", &mut raw_kept);
                    for p in raw_kept {
                        step_kept.push(friendly_kept_name(&p, &before_snapshot));
                    }
                    let did = cur_val != was;
                    if did {
                        project_changed = true;
                    }
                    did
                }
                TonightRevert::Move {
                    before_target,
                    after_target,
                } => {
                    let dx = (self.companion.target[0] - after_target[0]).abs();
                    let dy = (self.companion.target[1] - after_target[1]).abs();
                    if dx <= 0.02 && dy <= 0.02 {
                        self.move_companion_to(*before_target, false);
                        true
                    } else {
                        step_kept.push("companion position".into());
                        false
                    }
                }
                TonightRevert::Mood { before, after } => {
                    if self.companion.mood == *after {
                        self.companion.turn.set_base_mood(*before);
                        self.companion.mood = *before;
                        true
                    } else {
                        step_kept.push("companion mood".into());
                        false
                    }
                }
                TonightRevert::Card { before, after } => {
                    if &self.companion.card == after {
                        self.companion.card.clone_from(before);
                        true
                    } else {
                        step_kept.push("companion card".into());
                        false
                    }
                }
                TonightRevert::Quiet { before_quiet } => {
                    if !before_quiet {
                        self.companion.tell.quiet_until = None;
                        self.companion.tell.focus_mode = false;
                        self.call_companion_back();
                    }
                    true
                }
                // Filtered out above; never marked undone, since nothing was reversed.
                TonightRevert::LetGo => continue 'entries,
            };

            if step_reverted {
                reverted += 1;
            }
            step_kept.sort();
            step_kept.dedup();
            kept_all.extend(step_kept.iter().cloned());

            let slot = &mut self.bus.tonight[idx];
            slot.undone = true;
            slot.kept_names = step_kept;
            if let Some(mark_id) = slot.history_mark_id {
                self.history.set_mark_undone(mark_id, true);
            }
            if let Some(turn_id) = slot.tell_turn_id {
                if let Some(t) = self
                    .companion
                    .tell
                    .turns
                    .iter_mut()
                    .find(|t| t.id == turn_id)
                {
                    t.undone = true;
                }
            }
        }

        if project_changed {
            match serde_json::from_value::<Project>(cur_val) {
                Ok(rebuilt) => {
                    let _ = self.edit_named("Undo what companion did tonight", |p| *p = rebuilt);
                    self.reload_sources();
                }
                Err(e) => {
                    let msg = format!("Could not rebuild the show: {e}");
                    self.status.clone_from(&msg);
                    return TonightUndoReport {
                        reverted: 0,
                        kept: kept_all,
                        message: msg,
                        too_old,
                    };
                }
            }
        }

        kept_all.sort();
        kept_all.dedup();
        let mut message = if kept_all.is_empty() {
            format!(
                "Undid {}.",
                lumap_core::words::count(reverted, "companion change")
            )
        } else if reverted == 0 {
            format!(
                "Left alone (you changed it afterwards): {}.",
                kept_all.join(", ")
            )
        } else {
            format!(
                "Undid {}; kept your later edits to {}.",
                lumap_core::words::count(reverted, "companion change"),
                kept_all.join(", ")
            )
        };
        message.push_str(&too_old_note(too_old));
        self.status.clone_from(&message);
        self.remote_dirty = true;
        TonightUndoReport {
            reverted,
            kept: kept_all,
            message,
            too_old,
        }
    }
}
