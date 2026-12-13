use std::io::{self, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use log::warn;
use serde::Deserialize;

use crate::wm::{State, Window, Workspace};

pub struct Vilewm {
    path: PathBuf,
    buffer: Vec<u8>,
}

#[derive(Deserialize)]
pub struct Snapshot {
    version: u32,
    focused_output: Option<String>,
    pub focused_window: Option<u64>,
    pub dismiss_serial: u64,
    outputs: Vec<Output>,
    windows: Vec<WindowEntry>,
}

#[derive(Deserialize)]
struct Output {
    name: String,
    workspaces: Vec<WorkspaceEntry>,
}

#[derive(Deserialize)]
struct WorkspaceEntry {
    id: u64,
    active: bool,
    selected_window: Option<u64>,
}

#[derive(Deserialize)]
struct WindowEntry {
    id: u64,
    workspace: Option<u64>,
    app_id: Option<String>,
    pid: Option<i32>,
}

impl Snapshot {
    pub fn into_state(self) -> State {
        let workspaces = self
            .outputs
            .into_iter()
            .flat_map(|output| {
                let focused = Some(&output.name) == self.focused_output.as_ref();
                output
                    .workspaces
                    .into_iter()
                    .enumerate()
                    .map(move |(index, ws)| Workspace {
                        id: ws.id,
                        idx: index + 1,
                        output: Some(output.name.clone()),
                        is_active: ws.active,
                        is_focused: ws.active && focused,
                        is_urgent: false,
                        active_window_id: ws.selected_window,
                    })
            })
            .collect();
        let windows = self
            .windows
            .into_iter()
            .map(|win| {
                (
                    win.id,
                    Window {
                        id: win.id,
                        app_id: win.app_id,
                        pid: win.pid,
                        workspace_id: win.workspace,
                        is_focused: Some(win.id) == self.focused_window,
                        is_urgent: false,
                    },
                )
            })
            .collect();
        (workspaces, windows)
    }
}

impl Vilewm {
    pub fn connect() -> io::Result<(Self, UnixStream)> {
        let path = socket_path().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "VileWM socket path unavailable")
        })?;
        let mut stream = UnixStream::connect(&path)?;
        stream.set_write_timeout(Some(Duration::from_millis(250)))?;
        stream.write_all(b"watch\n")?;
        stream.set_nonblocking(true)?;
        Ok((
            Self {
                path,
                buffer: Vec::new(),
            },
            stream,
        ))
    }

    pub fn read_latest(&mut self, mut stream: &UnixStream) -> io::Result<Option<Snapshot>> {
        let snapshots: Vec<Snapshot> =
            vile_protocol::read_json_lines(&mut stream, &mut self.buffer)?;
        if let Some(snapshot) = snapshots.into_iter().last() {
            if snapshot.version != 1 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "unsupported VileWM IPC version",
                ));
            }
            Ok(Some(snapshot))
        } else {
            Ok(None)
        }
    }

    pub fn action(&self, action: &str, id: u64) {
        if let Err(err) = self.send_action(action, id) {
            warn!("VileWM {action} {id}: {err}");
        }
    }

    fn send_action(&self, action: &str, id: u64) -> io::Result<()> {
        #[derive(Deserialize)]
        struct Reply {
            ok: bool,
            error: Option<String>,
        }

        let mut stream = UnixStream::connect(&self.path)?;
        let timeout = Some(Duration::from_millis(250));
        stream.set_read_timeout(timeout)?;
        stream.set_write_timeout(timeout)?;
        writeln!(stream, "{action} {id}")?;
        let reply: Reply = vile_protocol::read_json_line(&mut stream)?;
        if !reply.ok {
            return Err(io::Error::other(
                reply.error.unwrap_or_else(|| "command rejected".into()),
            ));
        }
        Ok(())
    }
}

fn socket_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("VILEWM_SOCKET").filter(|path| !path.is_empty()) {
        return Some(path.into());
    }
    let mut display = std::env::var_os("WAYLAND_DISPLAY")?;
    display.push(".vilewm.sock");
    let path = PathBuf::from(display);
    if path.is_absolute() {
        Some(path)
    } else {
        Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_preserves_ids_order_and_focus_across_outputs() {
        let snapshot: Snapshot = serde_json::from_str(r#"{
            "version":1,"focused_output":"eDP-1","focused_window":15,"dismiss_serial":0,
            "outputs":[
                {"name":"DP-1","workspaces":[{"id":1,"active":true}]},
                {"name":"eDP-1","workspaces":[{"id":9,"active":false},{"id":12,"active":true,"selected_window":15}]}
            ],
            "windows":[{"id":15,"workspace":12,"app_id":"foot","pid":734}]
        }"#).unwrap();
        let (workspaces, windows) = snapshot.into_state();
        assert!(workspaces[0].is_active && !workspaces[0].is_focused);
        assert_eq!(workspaces[2].idx, 2);
        assert_eq!(workspaces[2].id, 12);
        assert!(workspaces[2].is_focused);
        assert_eq!(workspaces[2].active_window_id, Some(15));
        assert!(windows[&15].is_focused);
        assert_eq!(windows[&15].workspace_id, Some(12));
    }
}
