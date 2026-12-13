use std::collections::{HashMap, HashSet};
use std::os::unix::net::UnixStream;

use vile_protocol::config::WindowManager;

use crate::{niri::Niri, vilewm::Vilewm};

#[derive(Debug, PartialEq)]
pub struct Workspace {
    pub id: u64,
    pub idx: usize,
    pub output: Option<String>,
    pub is_urgent: bool,
    pub is_active: bool,
    pub is_focused: bool,
    pub active_window_id: Option<u64>,
}

impl From<&niri_ipc::Workspace> for Workspace {
    fn from(ws: &niri_ipc::Workspace) -> Self {
        Self {
            id: ws.id,
            idx: ws.idx.into(),
            output: ws.output.clone(),
            is_urgent: ws.is_urgent,
            is_active: ws.is_active,
            is_focused: ws.is_focused,
            active_window_id: ws.active_window_id,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Window {
    pub id: u64,
    pub app_id: Option<String>,
    pub pid: Option<i32>,
    pub workspace_id: Option<u64>,
    pub is_focused: bool,
    pub is_urgent: bool,
}

impl From<&niri_ipc::Window> for Window {
    fn from(window: &niri_ipc::Window) -> Self {
        Self {
            id: window.id,
            app_id: window.app_id.clone(),
            pid: window.pid,
            workspace_id: window.workspace_id,
            is_focused: window.is_focused,
            is_urgent: window.is_urgent,
        }
    }
}

pub type State = (Vec<Workspace>, HashMap<u64, Window>);

pub enum Wm {
    Niri(Niri),
    Vilewm(Vilewm),
}

impl Wm {
    pub fn connect(mode: WindowManager) -> Option<(Self, UnixStream, Option<State>)> {
        match mode {
            WindowManager::Niri => {
                let (mut niri, stream) = Niri::connect()?;
                let state = niri.refresh().map(|(workspaces, windows)| {
                    (
                        workspaces,
                        windows.into_iter().map(|win| (win.id, win)).collect(),
                    )
                });
                Some((Self::Niri(niri), stream, state))
            }
            WindowManager::Vilewm => {
                let (vilewm, stream) = Vilewm::connect().ok()?;
                Some((Self::Vilewm(vilewm), stream, None))
            }
        }
    }

    pub fn focus_workspace(&mut self, output: &str, id: u64) {
        match self {
            Self::Niri(niri) => niri.focus_workspace(output, id),
            Self::Vilewm(vilewm) => vilewm.action("focus-workspace", id),
        }
    }

    pub fn focus_window(&mut self, id: u64) {
        match self {
            Self::Niri(niri) => niri.focus_window(id),
            Self::Vilewm(vilewm) => vilewm.action("focus-window", id),
        }
    }
}

pub fn occupied_workspace_ids(windows: &HashMap<u64, Window>) -> HashSet<u64> {
    windows
        .values()
        .filter_map(|win| win.workspace_id)
        .collect()
}

pub fn workspaces_for<'a>(
    state: &'a [Workspace],
    output: &str,
    occupied: &HashSet<u64>,
) -> Vec<&'a Workspace> {
    let mut list: Vec<&Workspace> = state
        .iter()
        .filter(|ws| {
            ws.output.as_deref() == Some(output) && (ws.is_active || occupied.contains(&ws.id))
        })
        .collect();
    list.sort_by_key(|ws| ws.idx);
    list
}

/// Whether a window-focus event means the user clicked away from an exclusive bar prompt.
pub fn should_yield_grab(
    grab_window: Option<u64>,
    lost_window_focus: bool,
    new_focus: Option<u64>,
) -> bool {
    match new_focus {
        None => false,
        Some(id) => lost_window_focus || grab_window != Some(id),
    }
}
