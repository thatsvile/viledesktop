use std::io::Write;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde_json::Value;
use vile_protocol::{paths::vilewm_socket_path, read_json_line};

pub fn pick_output_name() -> Result<String> {
    let Some(path) = vilewm_socket_path().filter(|path| {
        path.exists()
            || std::env::var_os("XDG_CURRENT_DESKTOP").is_some_and(|name| name == "VileWM")
    }) else {
        return crate::niri::pick_output_name();
    };

    let mut stream = UnixStream::connect(&path)
        .with_context(|| format!("connecting to VileWM at {}", path.display()))?;
    let timeout = Some(Duration::from_secs(2));
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)?;
    stream.write_all(b"state\n")?;
    let state: Value = read_json_line(&mut stream).context("reading VileWM output state")?;
    output_name(&state)
}

fn output_name(state: &Value) -> Result<String> {
    if state["version"].as_u64() != Some(1) {
        bail!("unsupported VileWM IPC version");
    }
    state["pointer_output"]
        .as_str()
        .or_else(|| state["focused_output"].as_str())
        .or_else(|| state["outputs"].get(0)?.get("name")?.as_str())
        .map(str::to_owned)
        .context("no enabled VileWM outputs")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn prefers_pointer_and_falls_back_to_focus_or_first_output() {
        let mut state = json!({
            "version": 1,
            "pointer_output": "DP-2",
            "focused_output": "eDP-1",
            "outputs": [{"name": "HDMI-A-1"}, {"name": "DP-2"}, {"name": "eDP-1"}]
        });
        assert_eq!(output_name(&state).unwrap(), "DP-2");
        state["pointer_output"] = Value::Null;
        assert_eq!(output_name(&state).unwrap(), "eDP-1");
        state["focused_output"] = Value::Null;
        assert_eq!(output_name(&state).unwrap(), "HDMI-A-1");
        state["outputs"] = json!([]);
        assert!(output_name(&state).is_err());
        state["version"] = json!(2);
        assert!(output_name(&state).is_err());
    }
}
