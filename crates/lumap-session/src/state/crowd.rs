//! Editor 10 Hz crowd poll/apply loop, wall bar rendering state, cheering wall edge glow,
//! and tie / zero-vote fallback to the active game's own decision.

use super::Editor;
use lumap_control::web::crowd::{
    remote_crowd_view, CheerResult, CrowdAggregator, CrowdRouteAction, RemoteCrowdState, VoteResult,
};
use lumap_core::arcade::crowd::{
    draw_crowd_overlay, CheerGlow, Choice, CrowdDecision, CrowdPrompt, CrowdVoteTally,
    WallCrowdOverlay, CROWD_ROUND_SECS,
};
use lumap_core::arcade::RoomGame;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// Duration of one crowd voting round in milliseconds (10 seconds).
const ROUND_MS: u64 = 10_000;

/// What a phone is told when every place in the crowd is taken by phones that vote.
const CROWD_FULL: &str = "The crowd is full for a moment. Try again in a few seconds.";

/// Outcome of a single [`CrowdController::step`] tick.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CrowdTickOutcome {
    /// True when the active prompt, tally, or round changed so SSE state should republish.
    pub dirty: bool,
    /// Decision produced if a 10-second voting round just closed.
    pub closed_decision: Option<CrowdDecision>,
}

/// Per-session crowd voting & cheering controller held alongside the running built-in game.
#[derive(Debug)]
pub struct CrowdController {
    /// Lock-free aggregator shared with HTTP remote handlers.
    pub aggregator: Arc<CrowdAggregator>,
    round_id: u64,
    round_started_ms: u64,
    active_prompt: Option<CrowdPrompt>,
    last_tally: CrowdVoteTally,
    last_decision: CrowdDecision,
    cheer_glow: CheerGlow,
    bar_share: f32,
    applied_choices: u64,
    fallback_rounds: u64,
}

impl Default for CrowdController {
    fn default() -> Self {
        Self::new()
    }
}

impl CrowdController {
    /// Creates a fresh crowd controller with its own lock-free [`CrowdAggregator`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            aggregator: Arc::new(CrowdAggregator::new()),
            round_id: 0,
            round_started_ms: 0,
            active_prompt: None,
            last_tally: CrowdVoteTally::default(),
            last_decision: CrowdDecision::NoVotes,
            cheer_glow: CheerGlow::default(),
            bar_share: 0.5,
            applied_choices: 0,
            fallback_rounds: 0,
        }
    }

    /// Resets rounds, tallies, and cheer glow for a newly started or stopped game.
    pub fn reset(&mut self) {
        self.aggregator.reset();
        self.round_id = 0;
        self.round_started_ms = 0;
        self.active_prompt = None;
        self.last_tally = CrowdVoteTally::default();
        self.last_decision = CrowdDecision::NoVotes;
        self.cheer_glow.reset();
        self.bar_share = 0.5;
        self.applied_choices = 0;
        self.fallback_rounds = 0;
    }

    /// At **Party's over**: ends the open round without counting it and forgets every phone
    /// (its vote, cheer and Watch), since they are of guests sent home, so none of them
    /// changes the game. The round number goes on from where it was, so the next round is a
    /// new one: a vote for the ended round is refused as stale. The game's own choice stands
    /// until the next round opens, with the next frame if the game still offers one.
    pub fn end_party(&mut self) {
        self.aggregator.reset();
        self.active_prompt = None;
        self.last_tally = CrowdVoteTally::default();
        self.bar_share = 0.5;
    }

    /// Advances cheer decay, polls the aggregator at 10 Hz, and closes/starts 10-second rounds.
    pub fn step(&mut self, game: &mut dyn RoomGame, dt: f32, now_ms: u64) -> CrowdTickOutcome {
        let mut outcome = CrowdTickOutcome::default();
        self.cheer_glow.step(dt);

        if let Some(summary) = self.aggregator.poll_10hz(now_ms) {
            if summary.new_cheers > 0 {
                self.cheer_glow.push_cheers(summary.new_cheers);
                outcome.dirty = true;
            }
            if summary.tally.votes != self.last_tally.votes {
                self.last_tally = summary.tally;
                outcome.dirty = true;
            }
        }

        let target_share = self.last_tally.share_first();
        let lerp = (dt.max(0.0) * 8.0).min(1.0);
        self.bar_share += (target_share - self.bar_share) * lerp;

        let offered = game.crowd_choice();
        match offered {
            None => {
                if self.active_prompt.is_some() {
                    self.active_prompt = None;
                    self.aggregator.clear_round();
                    self.last_tally = CrowdVoteTally::default();
                    self.bar_share = 0.5;
                    outcome.dirty = true;
                }
            }
            Some(choices) => {
                if self.active_prompt.is_none() {
                    self.begin_round(choices, now_ms);
                    outcome.dirty = true;
                } else if now_ms.saturating_sub(self.round_started_ms) >= ROUND_MS {
                    let decision = self.close_round(game);
                    outcome.closed_decision = Some(decision);
                    if let Some(next_choices) = game.crowd_choice() {
                        self.begin_round(next_choices, now_ms);
                    } else {
                        self.active_prompt = None;
                        self.aggregator.clear_round();
                    }
                    outcome.dirty = true;
                } else if let Some(prompt) = self.active_prompt.as_mut() {
                    let elapsed = now_ms.saturating_sub(self.round_started_ms);
                    let secs = ((ROUND_MS.saturating_sub(elapsed)) as f32 / 1000.0)
                        .clamp(0.0, CROWD_ROUND_SECS)
                        .ceil();
                    if (prompt.seconds_left - secs).abs() >= 0.5 {
                        prompt.seconds_left = secs;
                        self.aggregator.set_seconds_left(secs);
                    }
                }
            }
        }

        outcome
    }

    fn begin_round(&mut self, choices: [Choice; 2], now_ms: u64) {
        self.round_id += 1;
        self.round_started_ms = now_ms;
        let prompt = CrowdPrompt {
            round_id: self.round_id,
            prompt: "Crowd vote".into(),
            choices,
            seconds_left: CROWD_ROUND_SECS,
        };
        self.aggregator.start_round(self.round_id, prompt.clone());
        self.active_prompt = Some(prompt);
        self.last_tally = CrowdVoteTally {
            round_id: self.round_id,
            votes: [0, 0],
            cheers: 0,
        };
        self.bar_share = 0.5;
    }

    fn close_round(&mut self, game: &mut dyn RoomGame) -> CrowdDecision {
        let (tally, decision) = self.aggregator.finish_round();
        self.last_tally = tally;
        self.last_decision = decision;
        self.cheer_glow.push_cheers(tally.cheers);

        if let Some(idx) = decision.winner_index() {
            if let Some(prompt) = &self.active_prompt {
                game.apply_crowd_choice(&prompt.choices[idx]);
                self.applied_choices += 1;
            }
        } else {
            // Tie or zero votes: fall back cleanly to the game's own decision.
            self.fallback_rounds += 1;
        }
        decision
    }

    /// Wall bar and cheering edge-glow rendering state for the current frame.
    #[must_use]
    pub fn wall_overlay(&self) -> WallCrowdOverlay {
        WallCrowdOverlay {
            choices: self.active_prompt.as_ref().map(|p| p.choices.clone()),
            votes: self.last_tally.votes,
            bar_share: self.bar_share,
            seconds_left: self.active_prompt.as_ref().map_or(0.0, |p| p.seconds_left),
            cheer_intensity: self.cheer_glow.intensity,
            cheer_phase: self.cheer_glow.phase,
        }
    }

    /// Wire view for phones (`GET /api/game/crowd` or SSE `RemoteGame` embedding).
    #[must_use]
    pub fn remote_view(
        &self,
        caller_phone_id: Option<&str>,
        overflow_crowd_count: usize,
    ) -> RemoteCrowdState {
        let summary = self.aggregator.snapshot();
        let watching = caller_phone_id.is_some_and(|id| self.aggregator.is_watching(id));
        remote_crowd_view(&summary, overflow_crowd_count, watching)
    }

    /// Number of crowd choices applied to the game (strict majority wins).
    #[must_use]
    pub const fn applied_choices(&self) -> u64 {
        self.applied_choices
    }

    /// Number of rounds that fell back to the game's own decision (tie or 0 votes).
    #[must_use]
    pub const fn fallback_rounds(&self) -> u64 {
        self.fallback_rounds
    }

    /// Current cheering edge-glow intensity (`0.0..=1.0`).
    #[must_use]
    pub const fn cheer_intensity(&self) -> f32 {
        self.cheer_glow.intensity
    }
}

fn crowd_store() -> &'static Mutex<HashMap<u64, Arc<Mutex<CrowdController>>>> {
    static STORE: OnceLock<Mutex<HashMap<u64, Arc<Mutex<CrowdController>>>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn controller_for(session_id: u64) -> Arc<Mutex<CrowdController>> {
    let mut map = crowd_store().lock().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(
        map.entry(session_id)
            .or_insert_with(|| Arc::new(Mutex::new(CrowdController::new()))),
    )
}

impl Editor {
    /// Returns the per-session [`CrowdController`] handle for [`ArcadeFrameSource`] overlays.
    #[must_use]
    pub(super) fn session_crowd_controller(&self) -> Arc<Mutex<CrowdController>> {
        controller_for(self.session_id)
    }

    /// Returns the lock-free [`CrowdAggregator`] handle for this editor session.
    #[must_use]
    pub fn crowd_aggregator(&self) -> Arc<CrowdAggregator> {
        let ctrl = controller_for(self.session_id);
        let guard = ctrl.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(&guard.aggregator)
    }

    /// Resets the crowd voting round, tallies, and edge glow when a built-in game starts or stops.
    pub fn reset_crowd(&mut self) {
        let ctrl = controller_for(self.session_id);
        ctrl.lock().unwrap_or_else(PoisonError::into_inner).reset();
        self.remote_dirty = true;
    }

    /// Ends the crowd's open vote at **Party's over**, uncounted ([`CrowdController::end_party`]).
    pub(super) fn end_crowd_round_at_partys_over(&mut self) {
        let ctrl = controller_for(self.session_id);
        ctrl.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .end_party();
        self.remote_dirty = true;
    }

    /// Runs one frame of the 10 Hz crowd poll/apply loop against the active built-in game.
    pub fn tick_crowd(&mut self, dt: f32, now_ms: u64) -> CrowdTickOutcome {
        let Some(arcade) = self.game.arcade.clone() else {
            return CrowdTickOutcome::default();
        };
        let ctrl = controller_for(self.session_id);
        let mut crowd = ctrl.lock().unwrap_or_else(PoisonError::into_inner);
        let mut game = arcade.lock().unwrap_or_else(PoisonError::into_inner);
        let outcome = crowd.step(&mut **game, dt, now_ms);
        drop(game);
        drop(crowd);
        if outcome.dirty {
            self.remote_dirty = true;
        }
        outcome
    }

    /// Applies a validated `/api/game/crowd/*` action from a remote phone.
    pub fn handle_crowd_route_action(
        &mut self,
        action: CrowdRouteAction,
        now_ms: u64,
    ) -> Result<bool, String> {
        let agg = self.crowd_aggregator();
        match action {
            CrowdRouteAction::From { address, action } => {
                // With no place given, the action below finds the crowd full and says so.
                agg.admit(action.phone_id(), address);
                self.handle_crowd_route_action(*action, now_ms)
            }
            CrowdRouteAction::Vote {
                phone_id,
                round_id,
                choice,
            } => match agg.cast_vote(&phone_id, round_id, choice) {
                VoteResult::Accepted => {
                    self.remote_dirty = true;
                    Ok(true)
                }
                VoteResult::AlreadyVoted => Err("You already voted in this round.".into()),
                VoteResult::StaleRound => Err("That voting round already ended.".into()),
                VoteResult::InvalidChoice => Err("Choose one of the two options.".into()),
                VoteResult::CapacityFull => Err(CROWD_FULL.into()),
            },
            CrowdRouteAction::Cheer { phone_id } => match agg.send_cheer(&phone_id, now_ms) {
                CheerResult::Accepted => {
                    self.remote_dirty = true;
                    Ok(true)
                }
                CheerResult::RateLimited { .. } => {
                    Err("Wait a moment before cheering again.".into())
                }
                CheerResult::CapacityFull => Err(CROWD_FULL.into()),
            },
            CrowdRouteAction::Watch {
                phone_id,
                watching,
                seat_id,
                seq,
            } => {
                if let Some(seat) = seat_id.filter(|_| watching) {
                    self.leave_phone_seat(&seat, seq);
                }
                if agg.set_watching(&phone_id, watching) {
                    self.remote_dirty = true;
                    Ok(true)
                } else {
                    Err(CROWD_FULL.into())
                }
            }
        }
    }

    /// Current wall bar and cheering edge-glow rendering state.
    #[must_use]
    pub fn wall_crowd_overlay(&self) -> WallCrowdOverlay {
        let ctrl = controller_for(self.session_id);
        let guard = ctrl.lock().unwrap_or_else(PoisonError::into_inner);
        guard.wall_overlay()
    }

    /// Draws the crowd wall bar and cheering edge glow onto an RGBA8 game frame buffer.
    pub fn render_crowd_on_frame(&self, width: u32, height: u32, rgba: &mut [u8]) {
        let overlay = self.wall_crowd_overlay();
        draw_crowd_overlay(width, height, rgba, &overlay);
    }

    /// Current crowd state snapshot for remote phone UI sync.
    #[must_use]
    pub fn remote_crowd_state(
        &self,
        caller_phone_id: Option<&str>,
        overflow_crowd_count: usize,
    ) -> RemoteCrowdState {
        let ctrl = controller_for(self.session_id);
        let guard = ctrl.lock().unwrap_or_else(PoisonError::into_inner);
        guard.remote_view(caller_phone_id, overflow_crowd_count)
    }
}

pub(super) fn overlay_sig(ov: &WallCrowdOverlay) -> u64 {
    let prompt_tag = u64::from(ov.choices.is_some());
    let votes = (u64::from(ov.votes[0]) << 32) ^ u64::from(ov.votes[1]);
    let anim = (u64::from(ov.bar_share.to_bits()) << 16)
        ^ u64::from(ov.cheer_intensity.to_bits())
        ^ u64::from(ov.seconds_left.to_bits());
    prompt_tag ^ votes ^ anim
}

pub(super) fn paint_arcade_with_crowd(
    game: &dyn RoomGame,
    dark: &mut lumap_core::arcade::Dark,
    crowd_overlay: &WallCrowdOverlay,
    width: u32,
    height: u32,
    rgba: &mut [u8],
) {
    game.render_rgba(width, height, rgba);
    draw_crowd_overlay(width, height, rgba, crowd_overlay);
    dark.put_out(width, height, rgba);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::arcade::{ArcadeInput, BeatCatch, CoolWall, GameKind, LightChase};
    use lumap_core::game::build_stage_kit;
    use lumap_core::project::demo_project;

    #[test]
    fn crowd_controller_polls_at_10hz_and_falls_back_on_tie_and_zero_votes() {
        let mut e = Editor::new(demo_project(), None);
        let kit = build_stage_kit(&demo_project());
        e.start_room_game(GameKind::BeatCatch);
        // Test directly against BeatCatch behind SharedGame so it does not rely on Night hub wiring.
        e.game.arcade = Some(Arc::new(Mutex::new(Box::new(BeatCatch::from_stage_kit(
            &kit,
        )))));
        e.reset_crowd();

        // While Waiting for Launch, BeatCatch offers no crowd choices.
        let idle = e.tick_crowd(0.05, 100);
        assert!(e.wall_crowd_overlay().choices.is_none());
        assert!(!idle.dirty);

        // Launch the game -> crowd round 1 starts.
        e.launch_builtin_game();
        e.tick_builtin_game(std::time::Instant::now(), ArcadeInput::default());
        e.reset_crowd();
        let started = e.tick_crowd(0.05, 200);
        assert!(started.dirty);
        assert!(e.wall_crowd_overlay().choices.is_some());
        let r1 = e.remote_crowd_state(None, 0).round_id;
        assert_eq!(r1, 1);

        // Round 1 closes with 0 votes after 10 seconds -> fallback to game decision.
        let r1_close = e.tick_crowd(0.05, 10_200);
        assert_eq!(r1_close.closed_decision, Some(CrowdDecision::NoVotes));
        let r2 = e.remote_crowd_state(None, 0).round_id;
        assert_eq!(r2, 2);

        // Round 2 gets an exact tie -> fallback to game decision.
        e.handle_crowd_route_action(
            CrowdRouteAction::Vote {
                phone_id: "p1".into(),
                round_id: 2,
                choice: 0,
            },
            10_300,
        )
        .unwrap();
        e.handle_crowd_route_action(
            CrowdRouteAction::Vote {
                phone_id: "p2".into(),
                round_id: 2,
                choice: 1,
            },
            10_350,
        )
        .unwrap();
        let r2_close = e.tick_crowd(0.05, 20_200);
        assert_eq!(r2_close.closed_decision, Some(CrowdDecision::Tie));

        // Round 3 gets strict majority + cheers -> applies choice & illuminates wall edge glow.
        let r3 = e.remote_crowd_state(None, 0).round_id;
        assert_eq!(r3, 3);
        e.handle_crowd_route_action(
            CrowdRouteAction::Vote {
                phone_id: "p1".into(),
                round_id: r3,
                choice: 0,
            },
            20_300,
        )
        .unwrap();
        e.handle_crowd_route_action(
            CrowdRouteAction::Cheer {
                phone_id: "p1".into(),
            },
            20_350,
        )
        .unwrap();
        e.tick_crowd(0.016, 20_400);
        assert!(e.wall_crowd_overlay().cheer_intensity > 0.1);
        let r3_close = e.tick_crowd(0.05, 30_200);
        assert_eq!(r3_close.closed_decision, Some(CrowdDecision::First));

        let mut frame = vec![0u8; 320 * 180 * 4];
        for px in frame.chunks_exact_mut(4) {
            px[3] = 255;
        }
        e.render_crowd_on_frame(320, 180, &mut frame);
        assert!(frame[0] > 0, "cheering wall edge glow rendered");

        // CoolWall & LightChase also step cleanly through CrowdController.
        for mut game in [
            Box::new(CoolWall::from_stage_kit(&kit)) as Box<dyn RoomGame>,
            Box::new(LightChase::from_stage_kit(&kit)) as Box<dyn RoomGame>,
        ] {
            let mut ctrl = CrowdController::new();
            game.step(
                0.02,
                ArcadeInput {
                    launch: true,
                    ..ArcadeInput::default()
                },
            );
            let out = ctrl.step(&mut *game, 0.02, 100);
            assert!(out.dirty);
            assert!(ctrl.wall_overlay().choices.is_some());
        }
    }
}
