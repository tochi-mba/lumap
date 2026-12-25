//! Referential and geometric checks.

use super::{is_valid_id, Issue, Project, SourceKind, SCHEMA_VERSION};
use crate::cammap::CamKey;
use crate::params::{ParamAddress, ParamValue};
use crate::rules::{RuleAction, RuleTrigger};
use crate::warp::Warp;
use std::collections::HashSet;

impl Project {
    #[allow(clippy::too_many_lines)]
    /// Checks referential integrity and geometry. Empty when the project is sound.
    pub fn validate(&self) -> Vec<Issue> {
        let mut issues = Vec::new();
        if self.schema_version > SCHEMA_VERSION {
            issues.push(Issue::err(format!(
                "schema_version {} is newer than {SCHEMA_VERSION}",
                self.schema_version
            )));
        }
        let mut seen = HashSet::new();
        for (what, ids) in [
            (
                "source",
                self.sources
                    .iter()
                    .map(|s| s.id.as_str())
                    .collect::<Vec<_>>(),
            ),
            (
                "output",
                self.outputs.iter().map(|o| o.id.as_str()).collect(),
            ),
            (
                "surface",
                self.surfaces.iter().map(|s| s.id.as_str()).collect(),
            ),
        ] {
            seen.clear();
            for id in ids {
                if !is_valid_id(id) {
                    issues.push(Issue::err(format!(
                        "{what} id {id:?} must match [A-Za-z0-9_-]+"
                    )));
                }
                if !seen.insert(id) {
                    issues.push(Issue::err(format!("duplicate {what} id {id:?}")));
                }
            }
        }
        seen.clear();
        for c in &self.cues {
            if !is_valid_id(&c.id) {
                issues.push(Issue::err(format!(
                    "cue id {:?} must match [A-Za-z0-9_-]+",
                    c.id
                )));
            }
            if !seen.insert(c.id.as_str()) {
                issues.push(Issue::err(format!("duplicate cue id {:?}", c.id)));
            }
        }
        for o in &self.outputs {
            if o.width == 0 || o.height == 0 {
                issues.push(Issue::err(format!(
                    "output {:?} has a zero dimension",
                    o.id
                )));
            }
            if o.width > 16384 || o.height > 16384 {
                issues.push(Issue::warn(format!(
                    "output {:?} is larger than 16384px",
                    o.id
                )));
            }
        }
        for s in &self.surfaces {
            if self.output(&s.output).is_none() {
                issues.push(Issue::err(format!(
                    "surface {:?} references unknown output {:?}",
                    s.id, s.output
                )));
            }
            if self.source(&s.source).is_none() {
                issues.push(Issue::err(format!(
                    "surface {:?} references unknown source {:?}",
                    s.id, s.source
                )));
            }
            if let Err(e) = s.warp.tessellate(1) {
                issues.push(Issue::err(format!(
                    "surface {:?} warp is invalid: {e}",
                    s.id
                )));
            }
            if !(0.0..=1.0).contains(&s.opacity) {
                issues.push(Issue::warn(format!(
                    "surface {:?} opacity {} is outside [0,1]",
                    s.id, s.opacity
                )));
            }
            for (i, m) in s.masks.iter().enumerate() {
                if !m.is_valid() {
                    issues.push(Issue::err(format!(
                        "surface {:?} mask {i} needs at least three finite points",
                        s.id
                    )));
                }
            }
        }
        self.validate_camera(&mut issues);
        self.validate_ambient(&mut issues);
        self.validate_game(&mut issues);
        self.validate_cues(&mut issues);
        self.validate_mappings(&mut issues);
        self.validate_rules(&mut issues);
        self.validate_companion(&mut issues);
        self.validate_viewpoints(&mut issues);
        self.validate_soundtrack(&mut issues);
        self.validate_countdown(&mut issues);
        self.validate_flashing(&mut issues);
        self.validate_numbers(&mut issues);
        if self.outputs.is_empty() {
            issues.push(Issue::warn("project has no outputs"));
        }
        issues
    }

    /// Room, paint and room-edges sources name a projector that exists, a room view content that
    /// exists and is not a room view; zones are well formed and unique.
    fn validate_camera(&self, issues: &mut Vec<Issue>) {
        for s in &self.sources {
            if let SourceKind::RoomView { content } = &s.kind {
                match self.source(content) {
                    None => issues.push(Issue::err(format!(
                        "room view {:?} shows unknown source {content:?}",
                        s.id
                    ))),
                    Some(c) if matches!(c.kind, SourceKind::RoomView { .. }) => {
                        issues.push(Issue::err(format!(
                            "room view {:?} shows another room view, {content:?}",
                            s.id
                        )));
                    }
                    Some(_) => {}
                }
            }
            if let SourceKind::Turns(turns) = &s.kind {
                for of in &turns.of {
                    match self.source(of).map(|c| &c.kind) {
                        None => issues.push(Issue::err(format!(
                            "{:?} takes turns with unknown source {of:?}",
                            s.id
                        ))),
                        Some(SourceKind::Turns(_) | SourceKind::RoomView { .. }) => {
                            issues.push(Issue::err(format!(
                                "{:?} takes turns with {of:?}, which has content of its own",
                                s.id
                            )));
                        }
                        Some(_) => {}
                    }
                }
            }
            if let SourceKind::Room { projector, .. }
            | SourceKind::Paint { projector, .. }
            | SourceKind::RoomEdges { projector, .. } = &s.kind
            {
                if self.output(projector).is_none() {
                    issues.push(Issue::err(format!(
                        "source {:?} draws on unknown output {projector:?}",
                        s.id
                    )));
                }
            }
        }
        let mut seen = HashSet::new();
        for z in &self.camera.zones {
            if !is_valid_id(&z.id) {
                issues.push(Issue::err(format!(
                    "camera zone id {:?} must match [A-Za-z0-9_-]+",
                    z.id
                )));
            }
            if !seen.insert(z.id.as_str()) {
                issues.push(Issue::err(format!("duplicate camera zone id {:?}", z.id)));
            }
            if !z.is_valid() {
                issues.push(Issue::err(format!(
                    "camera zone {:?} needs at least three corners inside the view",
                    z.id
                )));
            }
        }
    }

    fn validate_param_target(&self, context: &str, address: &str, issues: &mut Vec<Issue>) {
        let Ok(parsed) = ParamAddress::parse(address) else {
            issues.push(Issue::err(format!(
                "{context} has invalid parameter address {address:?}"
            )));
            return;
        };
        let segs: Vec<&str> = parsed.segments().iter().map(String::as_str).collect();
        match segs.as_slice() {
            ["surface", id, ..] if self.surface(id).is_none() => {
                issues.push(Issue::err(format!(
                    "{context} references unknown surface {id:?} in {address:?}"
                )));
            }
            ["output", id, ..] if self.output(id).is_none() => {
                issues.push(Issue::err(format!(
                    "{context} references unknown output {id:?} in {address:?}"
                )));
            }
            ["source", id, ..] if self.source(id).is_none() => {
                issues.push(Issue::err(format!(
                    "{context} references unknown source {id:?} in {address:?}"
                )));
            }
            ["cue", id, "go"] if !self.cues.iter().any(|c| c.id == *id) => {
                issues.push(Issue::err(format!(
                    "{context} references unknown cue {id:?} in {address:?}"
                )));
            }
            _ => {}
        }
    }

    fn validate_cues(&self, issues: &mut Vec<Issue>) {
        for c in &self.cues {
            if !c.fade_seconds.is_finite() || c.fade_seconds < 0.0 {
                issues.push(Issue::err(format!(
                    "cue {:?} fade_seconds must be finite and non-negative",
                    c.id
                )));
            }
            if let Some(follow) = c.follow_seconds {
                if !follow.is_finite() || follow < 0.0 {
                    issues.push(Issue::err(format!(
                        "cue {:?} follow_seconds must be finite and non-negative",
                        c.id
                    )));
                }
            }
            let ctx = format!("cue {:?}", c.id);
            for address in c.values.keys() {
                self.validate_param_target(&ctx, address, issues);
            }
        }
    }

    fn validate_mappings(&self, issues: &mut Vec<Issue>) {
        for (i, m) in self.midi.mappings.iter().enumerate() {
            if !m.min.is_finite() || !m.max.is_finite() {
                issues.push(Issue::err(format!(
                    "MIDI mapping {i} has non-finite min/max range"
                )));
            }
            self.validate_param_target(&format!("MIDI mapping {i}"), &m.address, issues);
        }
        for (i, m) in self.camera.map.mappings.iter().enumerate() {
            if !m.min.is_finite() || !m.max.is_finite() {
                issues.push(Issue::err(format!(
                    "camera mapping {i} has non-finite min/max range"
                )));
            }
            if let CamKey::Zone { zone } = &m.key {
                if !self.camera.zones.iter().any(|z| z.id == *zone) {
                    issues.push(Issue::err(format!(
                        "camera mapping {i} references unknown camera zone {zone:?}"
                    )));
                }
            }
            self.validate_param_target(&format!("camera mapping {i}"), &m.address, issues);
        }
    }

    #[allow(clippy::too_many_lines)]
    fn validate_rules(&self, issues: &mut Vec<Issue>) {
        let mut seen = HashSet::new();
        for r in &self.rules {
            if !is_valid_id(&r.id) {
                issues.push(Issue::err(format!(
                    "rule id {:?} must match [A-Za-z0-9_-]+",
                    r.id
                )));
            }
            if !seen.insert(r.id.as_str()) {
                issues.push(Issue::err(format!("duplicate rule id {:?}", r.id)));
            }
            if !r.cooldown_seconds.is_finite() || r.cooldown_seconds < 0.0 {
                issues.push(Issue::err(format!(
                    "rule {:?} cooldown_seconds must be finite and non-negative",
                    r.id
                )));
            }
            match &r.trigger {
                RuleTrigger::CueGo { cue } => {
                    let needle = cue.trim();
                    if !needle.is_empty()
                        && !self.cues.iter().any(|c| {
                            c.id.eq_ignore_ascii_case(needle) || c.name.eq_ignore_ascii_case(needle)
                        })
                    {
                        issues.push(Issue::err(format!(
                            "rule {:?} trigger references unknown cue {cue:?}",
                            r.id
                        )));
                    }
                }
                RuleTrigger::CameraZone { zone } => {
                    let needle = zone.trim();
                    if !needle.is_empty()
                        && needle != "*"
                        && !self
                            .camera
                            .zones
                            .iter()
                            .any(|z| z.id.eq_ignore_ascii_case(needle))
                    {
                        issues.push(Issue::err(format!(
                            "rule {:?} trigger references unknown camera zone {zone:?}",
                            r.id
                        )));
                    }
                }
                RuleTrigger::Schedule { hour, minute, .. } => {
                    if *hour >= 24 || *minute >= 60 {
                        issues.push(Issue::err(format!(
                            "rule {:?} schedule {hour:02}:{minute:02} is outside 00:00..=23:59",
                            r.id
                        )));
                    }
                }
                RuleTrigger::BatteryLow { threshold_pct } if !(1..=100).contains(threshold_pct) => {
                    issues.push(Issue::err(format!(
                        "rule {:?} battery threshold {threshold_pct} must be 1..=100",
                        r.id
                    )));
                }
                _ => {}
            }
            let ctx = format!("rule {:?}", r.id);
            for action in &r.actions {
                match action {
                    RuleAction::CueGo { cue } => {
                        let needle = cue.trim();
                        if !needle.is_empty() && !self.cues.iter().any(|c| c.id == needle) {
                            issues.push(Issue::err(format!(
                                "rule {:?} action references unknown cue {cue:?}",
                                r.id
                            )));
                        }
                    }
                    RuleAction::ShowSurface { surface, .. } => {
                        // A surface, or an ambient piece shown or hidden by its id.
                        let needle = surface.trim();
                        if !needle.is_empty()
                            && self.surface(needle).is_none()
                            && self.ambient.piece(needle).is_none()
                        {
                            issues.push(Issue::err(format!(
                                "rule {:?} action references unknown surface {surface:?} (nor an ambient piece)",
                                r.id
                            )));
                        }
                    }
                    RuleAction::FlashSurface { surface, .. } => {
                        let needle = surface.trim();
                        if !needle.is_empty() && self.surface(needle).is_none() {
                            issues.push(Issue::err(format!(
                                "rule {:?} action references unknown surface {surface:?}",
                                r.id
                            )));
                        }
                    }
                    RuleAction::AmbientPieceVisible { piece, .. }
                        if self.ambient.piece(piece.trim()).is_none() =>
                    {
                        issues.push(Issue::err(format!(
                            "rule {:?} action references unknown ambient piece {piece:?}",
                            r.id
                        )));
                    }
                    RuleAction::CreatureAct { pose, .. }
                        if crate::pet::PetPose::parse(pose).is_none() =>
                    {
                        issues.push(Issue::err(format!(
                            "rule {:?} pet pose {pose:?} is not one of idle, walk, sit, leap, sleep, greet",
                            r.id
                        )));
                    }
                    RuleAction::Param { address, value } => {
                        self.validate_param_target(&ctx, address, issues);
                        if matches!(value, ParamValue::Number(n) if !n.is_finite()) {
                            issues.push(Issue::err(format!(
                                "rule {:?} parameter {address:?} value is not a finite number",
                                r.id
                            )));
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn validate_companion(&self, issues: &mut Vec<Issue>) {
        let c = &self.companion;
        let proj = c.projector.trim();
        if !proj.is_empty() && self.output(proj).is_none() {
            issues.push(Issue::err(format!(
                "companion projector {:?} does not exist",
                c.projector
            )));
        }
        for s in &c.allowed_surfaces {
            if self.surface(s).is_none() {
                issues.push(Issue::err(format!(
                    "companion allowed_surfaces references unknown surface {s:?}"
                )));
            }
        }
        for s in &c.blocked_surfaces {
            if self.surface(s).is_none() {
                issues.push(Issue::err(format!(
                    "companion blocked_surfaces references unknown surface {s:?}"
                )));
            }
        }
        let mut seen = HashSet::new();
        for z in &c.dead_zones {
            if !is_valid_id(&z.id) {
                issues.push(Issue::err(format!(
                    "companion dead zone id {:?} must match [A-Za-z0-9_-]+",
                    z.id
                )));
            }
            if !seen.insert(z.id.as_str()) {
                issues.push(Issue::err(format!(
                    "duplicate companion dead zone id {:?}",
                    z.id
                )));
            }
            if z.rect.iter().any(|v| !v.is_finite()) || z.rect[2] <= 0.0 || z.rect[3] <= 0.0 {
                issues.push(Issue::err(format!(
                    "companion dead zone {:?} needs finite positive dimensions",
                    z.id
                )));
            }
        }
        for (name, val, allow_zero) in [
            ("screen_size[0]", c.screen_size[0], false),
            ("screen_size[1]", c.screen_size[1], false),
            ("home[0]", c.home[0], true),
            ("home[1]", c.home[1], true),
            ("move_speed", c.move_speed, false),
            ("max_blur_px", c.max_blur_px, false),
            ("min_light", c.min_light, true),
            ("idle_sleep_seconds", c.idle_sleep_seconds, true),
        ] {
            let ok = val.is_finite() && if allow_zero { val >= 0.0 } else { val > 0.0 };
            if !ok {
                issues.push(Issue::err(format!(
                    "companion {name} must be a finite {}",
                    if allow_zero {
                        "non-negative number"
                    } else {
                        "positive number"
                    }
                )));
            }
        }
    }

    fn validate_viewpoints(&self, issues: &mut Vec<Issue>) {
        let mut seen = HashSet::new();
        for vp in &self.viewpoints {
            if !is_valid_id(&vp.id) {
                issues.push(Issue::err(format!(
                    "viewpoint id {:?} must match [A-Za-z0-9_-]+",
                    vp.id
                )));
            }
            if !seen.insert(vp.id.as_str()) {
                issues.push(Issue::err(format!("duplicate viewpoint id {:?}", vp.id)));
            }
            if vp.pairs.iter().any(|(a, b)| {
                !a[0].is_finite() || !a[1].is_finite() || !b[0].is_finite() || !b[1].is_finite()
            }) {
                issues.push(Issue::err(format!(
                    "viewpoint {:?} contains non-finite coordinates",
                    vp.id
                )));
            }
        }
        for s in &self.sources {
            if let SourceKind::Illusion(cfg) = &s.kind {
                let vp_id = cfg.viewpoint.trim();
                if !vp_id.is_empty() && !self.viewpoints.iter().any(|v| v.id == vp_id) {
                    issues.push(Issue::err(format!(
                        "illusion source {:?} references unknown viewpoint {:?}",
                        s.id, cfg.viewpoint
                    )));
                }
                if cfg.position.iter().any(|v| !v.is_finite())
                    || !cfg.radius.is_finite()
                    || cfg.radius <= 0.0
                    || !cfg.spin_speed.is_finite()
                {
                    issues.push(Issue::err(format!(
                        "illusion source {:?} has invalid position, radius, or spin_speed",
                        s.id
                    )));
                }
            }
        }
    }

    fn validate_soundtrack(&self, issues: &mut Vec<Issue>) {
        let st = &self.soundtrack;
        if !st.crossfade.is_finite() || st.crossfade < 0.0 {
            issues.push(Issue::err(
                "soundtrack crossfade must be finite and non-negative",
            ));
        }
        if let Some(len) = st.length {
            if !len.is_finite() || len <= 0.0 {
                issues.push(Issue::err("soundtrack length must be finite and positive"));
            }
        }
        for (i, t) in st.tracks.iter().enumerate() {
            if t.path.trim().is_empty() {
                issues.push(Issue::err(format!(
                    "soundtrack track {i} has an empty path"
                )));
            }
            if !t.seconds.is_finite() || t.seconds <= 0.0 {
                issues.push(Issue::err(format!(
                    "soundtrack track {i} duration must be finite and positive"
                )));
            }
        }
    }

    fn validate_countdown(&self, issues: &mut Vec<Issue>) {
        let cd = &self.countdown;
        if !cd.seconds.is_finite()
            || cd.seconds <= 0.0
            || (cd.enabled && !(1.0..=120.0).contains(&cd.seconds))
        {
            issues.push(Issue::err(
                "countdown seconds must be finite and within 1..=120 seconds",
            ));
        }
    }

    /// A generator that flashes faster than is safe to show is only a warning: the show still
    /// renders, and whoever made it may know their audience.
    fn validate_flashing(&self, issues: &mut Vec<Issue>) {
        for s in &self.sources {
            if let SourceKind::Generator { pattern, speed, .. } = &s.kind {
                if let Some(warning) = pattern.photosensitivity_warning(*speed) {
                    issues.push(Issue::warn(format!("source {:?}: {warning}", s.id)));
                }
            }
        }
    }

    /// Every live value and every value a cue stores is a finite number: a NaN master or
    /// opacity renders black while the controls still show a number.
    fn validate_numbers(&self, issues: &mut Vec<Issue>) {
        let non_finite = |v: &ParamValue| matches!(v, ParamValue::Number(n) if !n.is_finite());
        if !self.master.is_finite() {
            issues.push(Issue::err("/show/master is not a finite number"));
        }
        for (address, value) in crate::cues::capture(self) {
            if non_finite(&value) {
                issues.push(Issue::err(format!("{address} is not a finite number")));
            }
        }
        for c in &self.cues {
            for (address, value) in &c.values {
                if non_finite(value) {
                    issues.push(Issue::err(format!(
                        "cue {:?} stores {address} as a value that is not a finite number",
                        c.id
                    )));
                }
            }
        }
    }

    /// True when [`Project::validate`] reports no errors.
    pub fn is_valid(&self) -> bool {
        self.validate().iter().all(|i| !i.error)
    }
}
