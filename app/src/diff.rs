//! Proof of concept for gpui 0.3 without jetdiff, which is still on gpui 0.2. Only the types
//! the rest of the app uses are left, and no diff opens.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use gpui::{App, AssetSource, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, SharedString, Window, actions, div};

actions!(diff, [Quit]);

pub struct View {
    focus: FocusHandle,
}

impl Render for View {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl Focusable for View {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

pub struct OpenSource {
    pub path: PathBuf,
    pub line: u32,
}

#[allow(dead_code)]
pub enum Side {
    Left,
    Right,
}

pub struct CommentWritten {
    pub path: String,
    pub line: u32,
    pub side: Side,
    pub code: String,
    pub text: String,
}

impl EventEmitter<OpenSource> for View {}
impl EventEmitter<CommentWritten> for View {}

pub type Diff = Result<Entity<View>, String>;

/// What a diff is read from, so a terminal that has moved to another folder gets that folder's diff.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub folder: PathBuf,
    pub pr: Option<String>,
}

pub fn setup(_: f32, _: &crate::theme::Theme, _: &mut App) {}

pub enum Read {}

pub fn read(_: &Path, _: Option<&str>) -> Result<Read, String> {
    Err("Diffen er ikke med i dette bygget av nerdr.".into())
}

pub fn set_theme(_: &crate::theme::Theme, _: &mut App) {}

pub fn set_font_size(_: f32, _: &mut App) {}

pub fn open(read: Read, _: f32, _: &mut App) -> Diff {
    match read {}
}

pub fn pr_number(url: &str) -> Option<u32> {
    url.rsplit_once("/pull/")?.1.split('/').next()?.parse().ok()
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        crate::topbar::Icons.load(path)
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        crate::topbar::Icons.list(path)
    }
}
