//! The calls a show's rules and wall buttons make: the one gate they pass, and what a person is
//! shown of them.

use super::words::{acts_on, call_key, does, named, plain_name, travels_in_clear};
use super::{Say, ShowCall};
use crate::state::Editor;
use lumap_control::webhook::{address_of, call_address, CallAddress};
use lumap_core::rules::{Rule, RuleAction};
use lumap_core::smart_home::SmartHomeTarget;
use std::collections::BTreeMap;

/// A call something in the show makes: what makes it, and the action's own words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Made {
    from: String,
    target_id: String,
    service: String,
    payload: String,
}

impl Made {
    fn by(from: &str, action: &RuleAction) -> Option<Self> {
        let RuleAction::CallWebhook {
            target_id,
            service,
            payload_json,
        } = action
        else {
            return None;
        };
        Some(Self {
            from: plain_name(from),
            target_id: target_id.trim().into(),
            service: service.clone(),
            payload: payload_json.clone(),
        })
    }
}

impl Editor {
    /// A person's own words for `address`: a yes to it, and to the plain messages the show
    /// already sends there (a Home Assistant service still has a yes of its own).
    pub(super) fn grant_address(&mut self, address: String) {
        let sent: Vec<String> = self
            .show_calls()
            .into_iter()
            .filter(|c| c.address == address && c.call == address)
            .map(|c| c.key)
            .collect();
        self.here.typed.extend(sent);
        self.here.typed_addresses.insert(address);
    }

    /// The calls a person's own edit of a rule added to it, or changed, count as typed, when the
    /// address they go to is one this computer already agreed to.
    pub fn typed_rule_calls(&mut self, before: &Rule, after: &Rule) {
        for action in &after.actions {
            if before.actions.contains(action) {
                continue;
            }
            let Some(made) = Made::by(&after.name, action) else {
                continue;
            };
            if let Ok((_, to)) = self.call_of(&made) {
                if self.here.address_ok(&to.address) {
                    self.here.typed.insert(call_key(&to));
                } else {
                    // No window over somebody typing: the rule's card says it waits.
                    self.here.later = true;
                }
            }
        }
    }

    /// The target of `made` as called here, and where the call goes.
    fn call_of(&self, made: &Made) -> Result<(SmartHomeTarget, CallAddress), String> {
        let id = made.target_id.trim();
        let target = self.smart_home_target_here(id).ok_or_else(|| {
            format!(
                "there is no smart home target called \"{}\"",
                plain_name(id)
            )
        })?;
        if target.url.trim().is_empty() {
            return Err(format!(
                "{} has no address on this computer: type it in Smart Home & Webhooks",
                plain_name(target.display_name())
            ));
        }
        let allow_non_lan = self.project.smart_home.allow_non_lan;
        let to = call_address(&target, &made.service, &made.payload, allow_non_lan)?;
        Ok((target, to))
    }

    /// The one gate every call from a rule or a wall button passes: the target to call, with
    /// this computer's token for it, or why nothing is sent. A call nobody has answered about is
    /// held: during a show the status line says so once, and the question waits until the show is
    /// over. `from` names what makes the call.
    pub(in crate::state) fn target_for_call(
        &mut self,
        from: &str,
        target_id: &str,
        service: &str,
        payload: &str,
    ) -> Result<SmartHomeTarget, String> {
        self.here.read_again();
        let made = Made {
            from: plain_name(from),
            target_id: target_id.trim().into(),
            service: service.into(),
            payload: payload.into(),
        };
        let (target, to) = self.call_of(&made)?;
        let what = named(&target, service, &to);
        let key = call_key(&to);
        match self.here.say(&to.address, &key) {
            Say::Yes => Ok(self.with_token_here(target)),
            Say::No => Err(format!(
                "Not sent: you said no to this show calling {what}. You can allow it in Smart \
                 Home & Webhooks."
            )),
            Say::Unanswered => {
                if !self.here.held.contains(&made) {
                    self.here.held.push(made);
                    self.here.later = false;
                }
                let why = format!(
                    "Not sent: this show wants to call {what}, and nobody has said yes to that \
                     on this computer. lumap asks you when no show is live."
                );
                if self.show_mode && self.here.said.insert(key) {
                    self.here.tell = Some(why.clone());
                }
                Err(why)
            }
        }
    }

    /// Every call the show's rules and wall buttons that are on can make, and the held ones,
    /// with what this computer says of each.
    #[must_use]
    pub fn show_calls(&self) -> Vec<ShowCall> {
        let rules = self.project.rules.iter().filter(|r| r.enabled);
        let buttons = lumap_core::spatial_menu::read_wall_buttons_config(&self.project).buttons;
        // A held call is asked about only while something in the show still makes it.
        let all: Vec<Made> = self
            .project
            .rules
            .iter()
            .flat_map(|r| r.actions.iter().filter_map(|a| Made::by("", a)))
            .chain(buttons.iter().filter_map(|b| Made::by("", &b.action)))
            .collect();
        let held = self.here.held.iter().filter(|h| {
            all.iter().any(|m| {
                (&m.target_id, &m.service, &m.payload) == (&h.target_id, &h.service, &h.payload)
            })
        });
        let made: Vec<Made> = rules
            .flat_map(|r| r.actions.iter().filter_map(|a| Made::by(&r.name, a)))
            .chain(
                buttons
                    .iter()
                    .filter(|b| b.enabled)
                    .filter_map(|b| Made::by(&b.label, &b.action)),
            )
            .chain(held.cloned())
            .collect();
        self.calls_of(made)
    }

    /// The calls one rule makes, on or off, with what this computer says of each.
    #[must_use]
    pub fn rule_calls(&self, rule: &Rule) -> Vec<ShowCall> {
        let made = rule.actions.iter().filter_map(|a| Made::by(&rule.name, a));
        self.calls_of(made.collect())
    }

    fn calls_of(&self, made: Vec<Made>) -> Vec<ShowCall> {
        let mut out: Vec<ShowCall> = Vec::new();
        let mut at: BTreeMap<String, usize> = BTreeMap::new();
        for m in made {
            // What cannot be called at all says why when it is tried; there is nothing to ask.
            let Ok((target, to)) = self.call_of(&m) else {
                continue;
            };
            let key = call_key(&to);
            if let Some(seen) = at.get(&key).and_then(|i| out.get_mut(*i)) {
                if !seen.from.contains(&m.from) {
                    seen.from.push(m.from);
                }
                continue;
            }
            at.insert(key.clone(), out.len());
            let token = address_of(&target.url).filter(|a| self.here.book.token(a).is_some());
            out.push(ShowCall {
                does: does(&target, &m.service),
                acts_on: acts_on(&target, &to.body),
                uses_token: token.is_some(),
                in_clear: token.is_some() && travels_in_clear(&to.address),
                say: self.here.say(&to.address, &key),
                address: to.address,
                call: to.call,
                key,
                from: vec![m.from],
            });
        }
        out
    }
}
