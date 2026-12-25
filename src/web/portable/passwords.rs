//! Work with the active native layout only. Never send password keystrokes
//! to a script renderer, a child frame or a page selected by its title.
use super::*;
use crate::credentials::{self as api, Login};
use crate::web::LoginTarget;
pub(super) const DEMO: &str = "violethue://passwords";

fn wipe_string(s: &mut String) {
    // Zeroing UTF-8 bytes leaves a valid string.
    for b in unsafe { s.as_bytes_mut() } {
        unsafe { std::ptr::write_volatile(b, 0) }
    }
    s.clear()
}
fn origin(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    (u.scheme() == "https" && u.username().is_empty() && u.password().is_none() && u.has_host())
        .then(|| u.origin().ascii_serialization())
}

pub(super) struct Post {
    pub url: String,
    pub fields: Vec<(String, String)>,
}
impl Drop for Post {
    fn drop(&mut self) {
        for (_, s) in &mut self.fields {
            wipe_string(s)
        }
    }
}

impl Document {
    pub(super) fn clear_secrets(&mut self) {
        for f in &mut self.layout.forms {
            if f.kind == FieldKind::Password {
                wipe_string(&mut f.value)
            }
        }
        self.proposal = None;
        self.post = None;
    }
    pub(super) fn login_target(&self, index: usize) -> Option<LoginTarget> {
        let generation = self.job.load(Ordering::Relaxed);
        if generation == 0
            || !self.work.interactive()
            || self.reader.as_ref().and_then(Reader::page_y).is_some()
        {
            return None;
        }
        let form = self.layout.forms.get(index)?;
        if !matches!(
            form.kind,
            FieldKind::Text | FieldKind::Password | FieldKind::Submit
        ) || !form.form_method.eq_ignore_ascii_case("post")
        {
            return None;
        }
        let origin = if self.url == DEMO {
            None
        } else {
            let site = origin(&self.url)?;
            let act = resolve_action(&self.url, &form.form_action)?;
            if origin(&act)? != site {
                return None;
            }
            Some(site)
        };
        let mut fields = self
            .layout
            .forms
            .iter()
            .enumerate()
            .filter(|(_, f)| f.form_id == form.form_id);
        let (password, p) = fields
            .clone()
            .find(|(_, f)| f.kind == FieldKind::Password)?;
        let username = fields
            .clone()
            .filter(|(i, f)| *i < password && f.kind == FieldKind::Text)
            .map(|(i, _)| i)
            .next_back()?;
        if p.name.is_empty()
            || self.layout.forms[username].name.is_empty()
            || fields.any(|(i, f)| i != password && f.kind == FieldKind::Password)
            || ![username, password].contains(&index) && form.kind != FieldKind::Submit
        {
            return None;
        }
        Some(LoginTarget {
            origin,
            generation,
            password,
            username,
        })
    }
    fn values(&self, t: &LoginTarget) -> Login {
        Login {
            username: self.layout.forms[t.username].value.clone(),
            password: self.layout.forms[t.password].value.clone(),
        }
    }
    pub(super) fn submit(&mut self, index: usize) -> Option<Message> {
        let target = self.login_target(index)?;
        let values = self.values(&target);
        if values.password.is_empty() {
            return Some(Message::Notice("Enter your password first"));
        }
        let form = &self.layout.forms[index];
        if self.url != DEMO {
            let mut fields = form.hidden_inputs.clone();
            fields.extend(
                self.layout
                    .forms
                    .iter()
                    .enumerate()
                    .filter(|(i, f)| {
                        f.form_id == form.form_id
                            && !f.name.is_empty()
                            && (matches!(
                                f.kind,
                                FieldKind::Text
                                    | FieldKind::Password
                                    | FieldKind::Textarea
                                    | FieldKind::Search
                            ) || *i == index && f.kind == FieldKind::Submit)
                    })
                    .map(|(_, f)| (f.name.clone(), f.value.clone())),
            );
            let url = resolve_action(&self.url, &form.form_action)?;
            self.post = Some(Post { url, fields });
            self.work = Work::Waiting {
                refresh: true,
                automatic: false,
            };
        }
        self.proposal = Some((target, values));
        self.input = None;
        Some(Message::Keyboard(false))
    }
}
fn resolve_action(base: &str, action: &str) -> Option<String> {
    let url = url::Url::parse(base).ok()?.join(action).ok()?;
    let checked = address::validated(url.as_str())?;
    let native = native::Url::parse(&checked)?;
    let base = native::Url::parse(base)?;
    (native.https && native.same_origin(&base)).then(|| native.document())
}
impl Portable {
    pub(super) fn active_login(&self, id: Id) -> Option<(LoginTarget, bool)> {
        let d = self.views.get(&id)?;
        let t = d.login_target(d.input?)?;
        let filled = !d.layout.forms[t.password].value.is_empty();
        Some((t, filled))
    }
    pub(super) fn offer_login(&self, id: Id) -> Option<&LoginTarget> {
        let d = self.views.get(&id)?;
        if !d.work.interactive() {
            return None;
        }
        d.proposal.as_ref().map(|p| &p.0)
    }
    pub(super) fn save_login_inner(&self, id: Id, t: &LoginTarget) -> std::io::Result<api::Ticket> {
        let d = self.views.get(&id).ok_or(std::io::ErrorKind::NotFound)?;
        if let Some((target, login)) = &d.proposal
            && target == t
            && d.work.interactive()
        {
            return api::request_save(t.origin.as_deref(), &login.username, &login.password);
        }
        if d.login_target(t.password).as_ref() != Some(t) {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
        let f = &d.layout.forms;
        api::request_save(
            t.origin.as_deref(),
            &f[t.username].value,
            &f[t.password].value,
        )
    }
    pub(super) fn fill_login(&mut self, id: Id, t: &LoginTarget, login: &Login) -> bool {
        let Some(d) = self.views.get_mut(&id) else {
            return false;
        };
        if d.login_target(t.password).as_ref() != Some(t) {
            return false;
        }
        let fields = &mut d.layout.forms;
        fields[t.username].value.clone_from(&login.username);
        wipe_string(&mut fields[t.password].value);
        fields[t.password].value.clone_from(&login.password);
        d.input = Some(t.password);
        self.queue.push((id, Message::Keyboard(true)));
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(url: &str, action: &str) -> Portable {
        let html = format!(
            r#"<form method="post" action="{action}"><input name="user"><input name="secret" type="password"><input type="submit" value="Login"></form>"#
        );
        let mut e = Portable::new();
        e.create(1, 1200);
        let v = e.views.get_mut(&1).unwrap();
        v.job.store(42, Ordering::Relaxed);
        v.url = url.into();
        v.layout = fixture_layout(&html).0;
        v.input = Some(0);
        e
    }
    #[test]
    fn only_same_origin_https_posts_are_eligible() {
        for (url, action) in [
            ("http://example.org", "/"),
            ("https://example.org", "//alt.example.org/"),
            ("https://example.org", "https://example.org:8443/post"),
            ("https://example.org", "http://example.org"),
            ("https://example.org", "javascript:void(0)"),
        ] {
            assert!(fixture(url, action).login(1).is_none(), "{url} {action}")
        }
        let mut e = fixture("https://example.org/login", "/account");
        e.views.get_mut(&1).unwrap().work = Work::Images;
        let (t, _) = e.login(1).unwrap();
        assert_eq!(t.origin.as_deref(), Some("https://example.org"));
        let l = Login {
            username: "robin".into(),
            password: "sample".into(),
        };
        assert!(e.fill(1, &t, &l));
        assert!(e.views[&1].post.is_none());
        e.views[&1].job.store(44, Ordering::Relaxed);
        assert!(!e.fill(1, &t, &l));
        assert!(!e.fill(2, &t, &l));
    }
    #[test]
    fn demo_has_no_web_identity_or_network_and_dismiss_drops_offer() {
        let mut e = fixture(DEMO, "");
        let (t, _) = e.login(1).unwrap();
        assert!(t.origin.is_none());
        let l = Login {
            username: "robin".into(),
            password: "sample".into(),
        };
        assert!(e.fill(1, &t, &l));
        e.send(1, Request::Key(2));
        assert!(e.proposal(1).is_some());
        assert!(e.views[&1].post.is_none());
        e.dismiss_proposal(1);
        assert!(e.proposal(1).is_none());
    }
    #[test]
    fn submit_requires_gesture_and_never_encodes_password_in_url() {
        let mut e = fixture("https://example.org/login", "/session");
        let (t, _) = e.login(1).unwrap();
        let l = Login {
            username: "robin".into(),
            password: "sample".into(),
        };
        e.fill(1, &t, &l);
        e.send(1, Request::Key(2));
        let post = e.views[&1].post.as_ref().unwrap();
        assert_eq!(post.url, "https://example.org/session");
        assert_eq!(post.fields[1].1, "sample");
        assert!(e.proposal(1).is_none());
    }
}
