//! Smart home outbound target and inbound webhook CRUD helpers for [`Editor`].

use super::Editor;
use lumap_core::project::Project;
use lumap_core::smart_home::{InboundHookConfig, SmartHomeTarget};
use lumap_core::undo::Command;

#[derive(Debug, Clone)]
struct SetSmartHomeTarget {
    id: String,
    before: SmartHomeTarget,
    after: SmartHomeTarget,
}

impl Command<Project> for SetSmartHomeTarget {
    fn apply(&self, p: &mut Project) {
        if let Some(slot) = p.smart_home.target_mut(&self.id) {
            *slot = self.after.clone();
        }
    }
    fn revert(&self, p: &mut Project) {
        if let Some(slot) = p.smart_home.target_mut(&self.id) {
            *slot = self.before.clone();
        }
    }
    fn coalesce_key(&self) -> Option<String> {
        Some(format!("smart-home-target:{}", self.id))
    }
    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        match later.as_any().downcast_ref::<Self>() {
            Some(l) if l.id == self.id => {
                self.after = l.after.clone();
                true
            }
            _ => false,
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[derive(Debug, Clone)]
struct SetInboundHook {
    id: String,
    before: InboundHookConfig,
    after: InboundHookConfig,
}

impl Command<Project> for SetInboundHook {
    fn apply(&self, p: &mut Project) {
        if let Some(slot) = p.smart_home.inbound_hook_mut(&self.id) {
            *slot = self.after.clone();
        }
    }
    fn revert(&self, p: &mut Project) {
        if let Some(slot) = p.smart_home.inbound_hook_mut(&self.id) {
            *slot = self.before.clone();
        }
    }
    fn coalesce_key(&self) -> Option<String> {
        Some(format!("smart-home-hook:{}", self.id))
    }
    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        match later.as_any().downcast_ref::<Self>() {
            Some(l) if l.id == self.id => {
                self.after = l.after.clone();
                true
            }
            _ => false,
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Editor {
    /// Adds an outbound smart home target with a unique id as one undo step.
    pub fn add_smart_home_target(&mut self, mut target: SmartHomeTarget) -> Option<String> {
        let stem = if target.id.trim().is_empty() {
            if target.is_home_assistant {
                "home_assistant"
            } else {
                "webhook"
            }
        } else {
            target.id.trim()
        }
        .to_string();
        let mut id = stem.clone();
        let mut n = 2usize;
        while self.project.smart_home.target(&id).is_some() {
            id = format!("{stem}_{n}");
            n += 1;
        }
        target.id.clone_from(&id);
        self.split_private_target(&mut target);
        let label = format!("Add smart home target {id}");
        if self.edit_named(label, move |p| p.smart_home.targets.push(target)) {
            Some(id)
        } else {
            None
        }
    }

    /// Updates an existing smart home target in place as one undo step.
    pub fn update_smart_home_target(&mut self, target: SmartHomeTarget) -> bool {
        self.update_smart_home_target_live(true, target)
    }

    /// Updates an existing smart home target, coalescing live typing until `commit`.
    pub fn update_smart_home_target_live(
        &mut self,
        commit: bool,
        mut target: SmartHomeTarget,
    ) -> bool {
        let Some(before) = self.project.smart_home.target(&target.id).cloned() else {
            return false;
        };
        self.split_private_target(&mut target);
        if before == target {
            if commit {
                self.history.commit();
            }
            return false;
        }
        let id = target.id.clone();
        let Some(slot) = self.project.smart_home.target_mut(&id) else {
            return false;
        };
        *slot = target.clone();
        self.history.push_applied(
            Some(format!("Edit smart home target {id}")),
            Box::new(SetSmartHomeTarget {
                id,
                before,
                after: target,
            }),
        );
        if commit {
            self.history.commit();
        }
        self.dirty = true;
        true
    }

    /// Removes a smart home target by id as one undo step.
    pub fn remove_smart_home_target(&mut self, id: &str) -> bool {
        let target_id = id.to_string();
        self.edit_named(format!("Remove smart home target {id}"), move |p| {
            p.smart_home.targets.retain(|t| t.id != target_id);
        })
    }

    /// Adds an inbound webhook endpoint with a unique id as one undo step. A hook given no secret
    /// gets a fresh random one, so a new hook is never open to the whole network.
    pub fn add_inbound_hook(&mut self, mut hook: InboundHookConfig) -> Option<String> {
        if !hook.has_secret() {
            match lumap_control::web::auth::try_fresh_secret() {
                Ok(sec) => hook.secret = sec,
                Err(why) => {
                    self.problem(&why);
                    return None;
                }
            }
        }
        let stem = if hook.id.trim().is_empty() {
            "doorbell"
        } else {
            hook.id.trim()
        }
        .to_string();
        let mut id = stem.clone();
        let mut n = 2usize;
        while self.project.smart_home.inbound_hook(&id).is_some() {
            id = format!("{stem}_{n}");
            n += 1;
        }
        hook.id.clone_from(&id);
        let secret = hook.secret.clone();
        let label = format!("Add inbound webhook {id}");
        if self.edit_named(label, move |p| p.smart_home.inbound_hooks.push(hook)) {
            self.remember_hook_secret(&id, &secret);
            Some(id)
        } else {
            None
        }
    }

    /// Updates an existing inbound webhook config in place as one undo step.
    pub fn update_inbound_hook(&mut self, hook: InboundHookConfig) -> bool {
        self.update_inbound_hook_live(true, hook)
    }

    /// Updates an existing inbound webhook config, coalescing live typing until `commit`.
    pub fn update_inbound_hook_live(&mut self, commit: bool, hook: InboundHookConfig) -> bool {
        let Some(before) = self.project.smart_home.inbound_hook(&hook.id).cloned() else {
            return false;
        };
        if before == hook {
            if commit {
                self.history.commit();
            }
            return false;
        }
        let id = hook.id.clone();
        let secret = hook.secret.clone();
        let Some(slot) = self.project.smart_home.inbound_hook_mut(&id) else {
            return false;
        };
        *slot = hook.clone();
        self.remember_hook_secret(&id, &secret);
        self.history.push_applied(
            Some(format!("Edit inbound webhook {id}")),
            Box::new(SetInboundHook {
                id,
                before,
                after: hook,
            }),
        );
        if commit {
            self.history.commit();
        }
        self.dirty = true;
        true
    }

    /// Removes an inbound webhook by id as one undo step.
    pub fn remove_inbound_hook(&mut self, id: &str) -> bool {
        let hook_id = id.to_string();
        let removed = self.edit_named(format!("Remove inbound webhook {id}"), move |p| {
            p.smart_home.inbound_hooks.retain(|h| h.id != hook_id);
        });
        if removed {
            self.remember_hook_secret(id, "");
        }
        removed
    }

    /// Updates the explicit opt-in allowing non-LAN outbound webhook targets as one undo step.
    pub fn set_smart_home_allow_non_lan(&mut self, allow: bool) -> bool {
        if self.project.smart_home.allow_non_lan == allow {
            return true;
        }
        self.edit_named("Toggle non-LAN smart home hosts", move |p| {
            p.smart_home.allow_non_lan = allow;
        })
    }
}
