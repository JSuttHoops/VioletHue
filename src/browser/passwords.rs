use super::*;
use crate::{credentials as api, web::LoginTarget};
pub(super) struct Handoff {
    id: Id,
    target: LoginTarget,
    ticket: api::Ticket,
    name: Option<String>,
    resume: Option<u64>,
}

// Only a label from a successful handoff. No provider enumeration, no disk.
pub(super) struct Account {
    origin: Option<String>,
    name: String,
    generation: u64,
    until: u64,
}
impl<E: Engine> Browser<E> {
    pub(crate) fn recent_account(&self, t: &LoginTarget) -> Option<&str> {
        self.recent_account
            .as_ref()
            .filter(|a| a.origin == t.origin && self.now < a.until && !a.name.is_empty())
            .map(|a| a.name.as_str())
    }
    fn remember_account(&mut self, t: &LoginTarget, name: String) {
        self.recent_account = api::session_clock().ok().map(|(generation, _)| Account {
            origin: t.origin.clone(),
            name,
            generation,
            until: self.now + 1_800_000,
        });
    }
    pub(super) fn ask_login(&mut self, save: bool) {
        let Some(id) = self
            .tabs
            .active()
            .filter(|i| Some(*i) == self.live && self.panel == Panel::Page && self.focused)
        else {
            return;
        };
        if self.handoff.is_some() {
            return;
        }
        let proposal = self.engine.proposal(id).cloned();
        let Some(t) = proposal
            .clone()
            .filter(|_| save)
            .or_else(|| self.engine.login(id).map(|p| p.0))
        else {
            return;
        };
        let result = if save {
            self.engine.save_login(id, &t)
        } else {
            api::request_fill(t.origin.as_deref())
        };
        match result {
            Ok(ticket) => {
                self.handoff = Some(Handoff {
                    id,
                    name: if save {
                        self.engine.login_name(id, &t)
                    } else {
                        None
                    },
                    target: t,
                    ticket,
                    resume: None,
                });
                if proposal.is_some() {
                    self.engine.dismiss_proposal(id)
                }
            }
            Err(_) => {
                self.recent_account = None;
                self.alert("Check password access in Privacy");
            }
        }
    }
    pub(super) fn resume_login(&mut self) {
        if let Some(h) = &mut self.handoff {
            h.resume = Some(self.now)
        }
        self.advertise_until = Some(self.now + 3500);
    }
    pub(super) fn poll_login(&mut self) {
        if !self.focused {
            return;
        }
        if self
            .advertise_until
            .is_some_and(|t| self.now >= t || api::advertise(api::Role::Browser).is_ok())
        {
            self.advertise_until = None;
            if self
                .recent_account
                .as_ref()
                .is_some_and(|a| api::session_clock().map(|c| c.0).ok() != Some(a.generation))
            {
                self.recent_account = None;
                self.dirty = true;
            }
        }
        let Some(h) = self.handoff.as_ref() else {
            return;
        };
        let Some(start) = h.resume else { return };
        let answer = api::take(h.ticket);
        if answer.is_err() && self.now.saturating_sub(start) < 1600 {
            return;
        }
        let h = self.handoff.take().unwrap();
        if self.live != Some(h.id) || self.tabs.active() != Some(h.id) || self.panel != Panel::Page
        {
            return;
        }
        let msg = match answer {
            Ok(api::Outcome::Filled(login)) if self.engine.fill(h.id, &h.target, &login) => {
                if let Some(t) = self.tabs.by_id_mut(h.id) {
                    t.protected_input = true;
                }
                self.remember_account(&h.target, login.username.clone());
                "Login filled"
            }
            Ok(api::Outcome::Saved) => {
                if let Some(name) = h.name {
                    self.remember_account(&h.target, name);
                }
                "Password saved"
            }
            Ok(api::Outcome::Declined) => "Cancelled",
            _ => "Password request ended",
        };
        self.alert(msg);
        self.dirty = true;
    }
}
