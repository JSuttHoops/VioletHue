//! The rendering boundary. All messages are addressed to a stable tab ID.
//! Input is in physical viewport pixels, with system UI and browser chrome removed.
use crate::tabs::Id;
use engine::violet::{Canvas, Rect};

#[cfg(feature = "full")]
mod frame;
#[cfg(feature = "full")]
mod ladybird;
mod portable;

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq)]
pub enum ScriptState {
    #[default]
    Off,
    Starting,
    Ready,
    Failed(&'static str),
}

#[cfg(all(feature = "full", violet_guest))]
/// # Safety
/// Invoke once before creating any threads, including input and network workers.
pub unsafe fn prepare_profile() {
    unsafe { ladybird::Ladybird::prepare() };
}
pub use portable::Portable as Backend;
#[cfg(not(violet_guest))]
pub use portable::{fixture_layout, fixture_pictures};

#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Load(String, i32),
    Offline(String, Box<str>),
    Traverse(i32, String, i32),
    Stop,
    Reload,
    Focus(bool),
    Visible(bool),
    Resize(i32),
    Tap(i32, i32),
    InspectLink(i32, i32),
    InspectArticle,
    Scroll(i32, i32, i32, i32),
    Zoom(i32, i32, f64),
    Text(String),
    Key(u32),
    Find(String, i32),
    Reader(Option<i32>, crate::reading::Reading),
}

pub type SiteLinks = std::sync::Arc<[(String, String)]>;

#[derive(Debug)]
pub enum Message {
    ScriptPage(String),
    Article(String, Option<Box<str>>),
    SiteMenu(SiteLinks),
    Started,
    Location(String),
    Title(String),
    Ready,
    Error(&'static str),
    Notice(&'static str),
    Keyboard(bool),
    Damage,
    Scroll(i32),
    Link(String),
    LinkTarget(String),
    Found(usize, usize),
    Icon(Option<Vec<u32>>),
    History(u32),
}

#[derive(Clone, PartialEq, Eq)]
pub struct LoginTarget {
    pub(crate) origin: Option<String>,
    pub(crate) generation: u64,
    pub(crate) username: usize,
    pub(crate) password: usize,
}
pub trait Engine {
    fn login(&self, _id: Id) -> Option<(LoginTarget, bool)> {
        None
    }
    fn login_name(&self, _id: Id, _target: &LoginTarget) -> Option<String> {
        None
    }
    fn proposal(&self, _id: Id) -> Option<&LoginTarget> {
        None
    }
    fn dismiss_proposal(&mut self, _id: Id) {}
    fn fill(&mut self, _id: Id, _target: &LoginTarget, _login: &crate::credentials::Login) -> bool {
        false
    }
    fn save_login(
        &self,
        _id: Id,
        _target: &LoginTarget,
    ) -> std::io::Result<crate::credentials::Ticket> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    const NAME: &'static str;
    const CAN_FIND: bool;
    const CAN_ZOOM: bool;
    const FULL: bool = false;
    fn preload(&mut self) {}
    fn scripts(&self) -> ScriptState {
        ScriptState::Off
    }
    fn create_script(&mut self, _id: Id, _h: i32) -> bool {
        false
    }
    fn pause(&mut self, id: Id) {
        self.close(id);
    }
    fn set_lightweight(&mut self, _id: Id, _on: bool) {}
    fn set_allowed_sites(&mut self, _sites: &[String]) {}
    fn set_protection(&mut self, _policy: engine::shield::Protection) {}
    fn blocked_count(&self) -> u64 {
        0
    }
    /// A successful paint replaces every pixel of the viewport.
    const OPAQUE_FRAME: bool = false;
    fn script_article(&mut self, _id: Id, _url: String, _source: Option<Box<str>>) {}
    fn reader_available(&self, _id: Id) -> bool {
        false
    }
    fn article(&self, _id: Id) -> Option<Box<str>> {
        None
    }
    fn reading_progress(&self, _id: Id) -> f32 {
        0.0
    }
    /// Jump within a live document. A saved offset comes from history.
    fn jump(&mut self, _id: Id, _url: &str, _saved: Option<i32>) -> Option<i32> {
        None
    }
    fn create(&mut self, id: Id, h: i32) -> bool;
    fn send(&mut self, id: Id, request: Request);
    fn close(&mut self, id: Id);
    fn pump(&mut self, out: &mut Vec<(Id, Message)>);
    fn paint(&self, id: Id, c: &mut Canvas, viewport: Rect) -> bool;
    fn trim(&mut self);
    fn has_work(&self) -> bool;
}
