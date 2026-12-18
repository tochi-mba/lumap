//! Per-widget control builders and Phone Remote DTO helpers for [`WidgetControlDeck`].

use super::{
    WidgetActionKind, WidgetControlAction, WidgetControlDeck, WidgetControlKind,
    WidgetControlPrefs, WidgetControlState,
};

/// Builds a [`WidgetControlDeck`] for an item with customizable primary action order.
#[must_use]
pub fn deck_for_kind(
    kind: WidgetControlKind,
    item_id: impl Into<String>,
    title: impl Into<String>,
    surface_id: impl Into<String>,
    state: WidgetControlState,
    prefs: &WidgetControlPrefs,
) -> WidgetControlDeck {
    let (mut primary_actions, supports_volume_slider, supports_seek_bar, preset_chips) =
        build_primary(kind, &state);
    let arrange_actions = build_arrange(kind, &state);
    apply_prefs_order(kind, &mut primary_actions, &arrange_actions, prefs);
    WidgetControlDeck {
        item_id: item_id.into(),
        title: title.into(),
        surface_id: surface_id.into(),
        kind,
        kind_label: kind.label().into(),
        state,
        primary_actions,
        arrange_actions,
        supports_volume_slider,
        supports_seek_bar,
        preset_chips,
    }
}

/// Convenience helper producing a phone/radial deck DTO from explicit item metadata.
#[must_use]
pub fn deck_for_item(
    kind: WidgetControlKind,
    item_id: &str,
    title: &str,
    surface_id: &str,
    state: WidgetControlState,
    prefs: &WidgetControlPrefs,
) -> WidgetControlDeck {
    deck_for_kind(kind, item_id, title, surface_id, state, prefs)
}

struct B(Vec<WidgetControlAction>);

impl B {
    fn push(&mut self, ls: &str, kind: WidgetActionKind, active: bool, arrange_only: bool) {
        let (l, s) = ls.split_once('|').unwrap_or((ls, ls));
        let (id, icon) = kind.meta();
        self.0.push(WidgetControlAction {
            id,
            label: l.into(),
            short_label: s.into(),
            icon: icon.into(),
            kind,
            primary: !arrange_only && self.0.is_empty(),
            destructive: kind.is_destructive(),
            active,
            arrange_only,
            hotkey: None,
        });
    }
    fn p(&mut self, ls: &str, k: WidgetActionKind) {
        self.push(ls, k, false, false);
    }
    fn a(&mut self, ls: &str, k: WidgetActionKind, on: bool) {
        self.push(ls, k, on, true);
    }
    fn t(&mut self, on: bool, pair: &str, k: WidgetActionKind) {
        let (a, b) = pair.split_once('/').unwrap_or((pair, pair));
        self.push(if on { a } else { b }, k, on, false);
    }
    fn chime(&mut self, muted: bool) {
        self.push(
            if muted {
                "Unmute chime|Chime on"
            } else {
                "Mute chime|Mute"
            },
            WidgetActionKind::ChimeMuteToggle,
            muted,
            false,
        );
    }
}

fn build_primary(
    kind: WidgetControlKind,
    st: &WidgetControlState,
) -> (Vec<WidgetControlAction>, bool, bool, Vec<String>) {
    use WidgetActionKind::{
        CycleAudioPreset, NextTrackOrSlide, PhotoFitToggle, PrevTrackOrSlide, SeekRelative,
        TestChimeOnWall, TimerAddMinutes, TimerReset, TimerStartPause, ToggleClock24h, ToggleLoop,
        ToggleMute, TogglePlayPause, VolumeDelta,
    };
    use WidgetControlKind as K;
    let chips = |s: &str| s.split('|').map(str::to_string).collect();
    let mut b = B(Vec::new());
    match kind {
        K::Video | K::NowPlaying => {
            let vid = kind == K::Video;
            let (f, r) = if vid {
                (
                    ("Seek +10s|+10s", SeekRelative(10)),
                    ("Seek -10s|-10s", SeekRelative(-10)),
                )
            } else {
                (
                    ("Next track|Next", NextTrackOrSlide),
                    ("Prev track|Prev", PrevTrackOrSlide),
                )
            };
            b.t(st.playing, "Pause/Play", TogglePlayPause);
            b.p(f.0, f.1);
            b.p("Vol +", VolumeDelta(10));
            b.t(st.muted, "Unmute/Mute", ToggleMute);
            b.p("Vol -", VolumeDelta(-10));
            b.p(r.0, r.1);
            if vid {
                b.t(st.looping, "Loop: On|Loop/Loop: Off|Loop", ToggleLoop);
                return (b.0, true, true, Vec::new());
            }
            (b.0, true, false, chips("Atelier|Minimal|Neon|Retro"))
        }
        K::Clock => {
            b.chime(st.chime_muted);
            b.p("Test chime on wall|Test chime", TestChimeOnWall);
            let pre = format!("Preset: {}|Preset", st.audio_preset_label);
            b.p(&pre, CycleAudioPreset);
            let h24 = "Use 12h clock|12h/Use 24h clock|24h";
            b.t(st.hours24, h24, ToggleClock24h);
            let ch = chips("Silent|Soft Quartz|Grandfather|Church Bells|Zen Bowl");
            (b.0, false, false, ch)
        }
        K::TimerPomodoro => {
            let tr = "Pause timer|Pause/Start timer|Start";
            b.t(st.timer_running, tr, TimerStartPause);
            b.p("+5 minutes|+5m", TimerAddMinutes(5));
            b.p("Reset timer|Reset", TimerReset);
            b.chime(st.chime_muted);
            (b.0, false, false, chips("15m|25m|45m"))
        }
        K::PhotoFrame => {
            let ps = "Pause slideshow|Pause/Resume slideshow|Play";
            b.t(st.playing, ps, TogglePlayPause);
            b.p("Next photo|Next", NextTrackOrSlide);
            b.p("Previous photo|Prev", PrevTrackOrSlide);
            b.p("Fit / Interval|Fit", PhotoFitToggle);
            (b.0, false, false, chips("6s|12s|30s"))
        }
        _ => (build_widget_primary(kind, st), false, false, Vec::new()),
    }
}

fn build_widget_primary(
    kind: WidgetControlKind,
    st: &WidgetControlState,
) -> Vec<WidgetControlAction> {
    use WidgetActionKind::{
        ClearBoard, DropQuickPin, PinToggle, QuickEditText, RefreshData, ReloadContent,
        SaveAtmosphere, ScrollStep, ShowHide, SnoozePin15m, ToggleCompactDetailed, ToggleFocus,
        TogglePinWakeZone, ToggleWindDown, TriggerWallButton, ZoomDelta,
    };
    use WidgetControlKind as K;
    let mut b = B(Vec::new());
    match kind {
        K::MessageBoard => {
            b.p("Edit text|Edit", QuickEditText);
            b.t(st.pinned, "Unpin board|Unpin/Pin board|Pin", PinToggle);
            b.p("Clear board|Clear", ClearBoard);
        }
        K::WeatherCalendar => {
            b.p("Refresh data|Refresh", RefreshData);
            b.t(
                st.compact,
                "Detailed view|Detailed/Compact view|Compact",
                ToggleCompactDetailed,
            );
        }
        K::WebLink => {
            b.p("Reload link|Reload", ReloadContent);
            b.p("Scroll down|Scroll +", ScrollStep(1));
            b.p("Scroll up|Scroll -", ScrollStep(-1));
            b.p("Zoom +", ZoomDelta(10));
            b.p("Zoom -", ZoomDelta(-10));
        }
        K::MemoryPin => {
            b.p("Snooze 15m|Snooze", SnoozePin15m);
            b.p("Wake zone|Zone", TogglePinWakeZone);
        }
        K::WallButton => {
            b.p("Press button|Press", TriggerWallButton);
            b.p("Evening wind-down|Wind-down", ToggleWindDown);
        }
        K::Companion => {
            b.t(st.pinned, "Unpin screen|Unpin/Pin here|Pin", PinToggle);
            b.p("Save atmosphere|Save", SaveAtmosphere);
            b.p("Toggle Focus|Focus", ToggleFocus);
        }
        _ => {
            b.t(st.visible, "Hide piece|Hide/Show piece|Show", ShowHide);
            b.p("Save atmosphere|Save", SaveAtmosphere);
            b.p("Drop quick pin|Pin", DropQuickPin);
        }
    }
    b.0
}

fn build_arrange(kind: WidgetControlKind, st: &WidgetControlState) -> Vec<WidgetControlAction> {
    use WidgetActionKind as W;
    use WidgetControlKind as K;
    let mut b = B(Vec::new());
    b.a("Grab & Move|Grab", W::GrabMove, false);
    b.a("Move to wall|Next wall", W::MoveToWall, false);
    if matches!(kind, K::Companion | K::MessageBoard) {
        let pin_l = if st.pinned { "Unpin" } else { "Pin" };
        b.a(pin_l, W::PinToggle, st.pinned);
    }
    if !matches!(kind, K::MemoryPin | K::WallButton) {
        let vis_l = if st.visible { "Hide" } else { "Show" };
        b.a(vis_l, W::ShowHide, st.visible);
    }
    b.a("Remove", W::Remove, false);
    b.0
}

fn apply_prefs_order(
    kind: WidgetControlKind,
    primary: &mut Vec<WidgetControlAction>,
    arrange: &[WidgetControlAction],
    prefs: &WidgetControlPrefs,
) {
    let Some(wanted) = prefs.primary_order.get(&kind).filter(|w| !w.is_empty()) else {
        return;
    };
    let mut out: Vec<_> = wanted
        .iter()
        .filter_map(|id| primary.iter().chain(arrange).find(|a| &a.id == id))
        .cloned()
        .collect();
    for (i, c) in out.iter_mut().enumerate() {
        (c.arrange_only, c.primary) = (false, i == 0);
    }
    for a in primary.iter() {
        if !out.iter().any(|o| o.id == a.id) {
            out.push(a.clone());
        }
    }
    if !out.is_empty() {
        *primary = out;
    }
}
