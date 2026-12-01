//! `vile --update` — refresh ~/.local/bin viledesktop binaries from upstream.
//!
//! Mode comes from config `update_mode`:
//! - `binaries`: shallow-clone the configured suite repo and install `dist/<arch>/` when newer
//! - `source`: shallow-clone and `cargo build --release` from `viledesktop/`

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};
use vile_protocol::{load_config, UpdateMode};

const BINS: &[&str] = &[
    "vile",
    "viledaemon",
    "vilebar",
    "vilecolors",
    "vilefolders",
    "vilewall",
    "vileshot",
    "vilefox",
];

pub fn run() -> Result<()> {
    let cfg = load_config().context("loading ~/.config/vile/config.json")?;
    let (repository, branch) = update_source_config()?;
    match cfg.update_mode {
        UpdateMode::Binaries => update_binaries(&repository, &branch),
        UpdateMode::Source => update_source(&repository, &branch),
    }
}

fn update_source_config() -> Result<(String, String)> {
    let user = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"))
        .join("vile/update-source.json");
    let system = PathBuf::from("/etc/viledesktop/update-source.json");
    let path = if user.is_file() { user } else { system };
    let config: serde_json::Value = if path.is_file() {
        serde_json::from_str(&fs::read_to_string(&path)?)
            .with_context(|| format!("reading {}", path.display()))?
    } else {
        serde_json::json!({})
    };
    let repository = std::env::var("VILEDESKTOP_REPO_URL").ok()
        .or_else(|| config["repository"].as_str().map(str::to_owned))
        .filter(|s| !s.trim().is_empty())
        .context("No desktop update repository configured. Install with --repo-url URL, or configure ~/.config/vile/update-source.json once the repository is published.")?;
    let branch = std::env::var("VILEDESKTOP_REPO_BRANCH")
        .ok()
        .or_else(|| config["branch"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "main".to_owned());
    if repository.starts_with('-') || branch.starts_with('-') || branch.is_empty() {
        bail!("invalid desktop update source or branch");
    }
    Ok((repository, branch))
}

fn cache_root() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(|| PathBuf::from(".cache"))
        .join("vile")
        .join("src")
}

fn stamp_path() -> PathBuf {
    cache_root().join("viledesktop.installed")
}

fn suite_checkout() -> PathBuf {
    cache_root().join("viledesktop")
}

fn local_bin_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".local").join("bin"))
        .unwrap_or_else(|| PathBuf::from(".local/bin"))
}

fn host_arch() -> Result<&'static str> {
    match std::env::consts::ARCH {
        "x86_64" => Ok("x86_64"),
        "aarch64" => Ok("aarch64"),
        other => bail!("unsupported architecture for vile --update: {other}"),
    }
}

fn read_stamp() -> Option<String> {
    fs::read_to_string(stamp_path())
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn write_stamp(version: &str) -> Result<()> {
    let root = cache_root();
    fs::create_dir_all(&root).with_context(|| format!("creating {}", root.display()))?;
    fs::write(stamp_path(), format!("{version}\n"))
        .with_context(|| format!("writing {}", stamp_path().display()))
}

fn ensure_repo(dir: &Path, repository: &str, branch: &str) -> Result<()> {
    fs::create_dir_all(dir.parent().unwrap_or(Path::new(".")))
        .with_context(|| format!("creating {}", dir.display()))?;

    let status = if dir.join(".git").is_dir() {
        run_git(dir, &["remote", "set-url", "origin", repository])?;
        run_git(dir, &["fetch", "--quiet", "--depth", "1", "origin", branch])?;
        run_git(dir, &["checkout", "-q", "-B", branch, "FETCH_HEAD"])?;
        run_git(dir, &["reset", "--quiet", "--hard", "FETCH_HEAD"])
    } else {
        if dir.exists() {
            fs::remove_dir_all(dir).with_context(|| format!("removing stale {}", dir.display()))?;
        }
        let parent = dir.parent().unwrap_or(Path::new("."));
        Command::new("git")
            .current_dir(parent)
            .args([
                "clone",
                "--quiet",
                "--depth",
                "1",
                "--branch",
                branch,
                repository,
                dir.file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("viledesktop"),
            ])
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "advice.detachedHead")
            .env("GIT_CONFIG_VALUE_0", "false")
            .status()
            .context("running git clone")
            .and_then(|s| {
                if s.success() {
                    Ok(())
                } else {
                    bail!("git clone failed with {s}");
                }
            })
    };
    status
}

fn run_git(dir: &Path, args: &[&str]) -> Result<()> {
    let status = Command::new("git")
        .current_dir(dir)
        .args(args)
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "advice.detachedHead")
        .env("GIT_CONFIG_VALUE_0", "false")
        .status()
        .with_context(|| format!("running git {}", args.join(" ")))?;
    if !status.success() {
        bail!("git {} failed with {status}", args.join(" "));
    }
    Ok(())
}

fn git_stdout(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .with_context(|| format!("running git {}", args.join(" ")))?;
    if !out.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn install_suite(checkout: &Path, mode: &str, repository: &str, branch: &str) -> Result<()> {
    let script = checkout.join("install.sh");
    if !script.is_file() {
        bail!("suite installer missing at {}", script.display());
    }
    let mut command = Command::new("sh");
    command.arg(&script).args([
        "--mode",
        mode,
        "--defer-user-setup",
        "--repo-url",
        repository,
        "--branch",
        branch,
    ]);
    // A caller that already provisioned dependencies can avoid nested APT use.
    if std::env::var("VILEDESKTOP_SKIP_DEPENDENCIES").as_deref() == Ok("1") {
        command.arg("--skip-dependencies");
    }
    let status = command
        .status()
        .context("running the desktop suite installer")?;
    if !status.success() {
        bail!("desktop suite installer failed with {status}");
    }
    // Keep the original updater's browser/native-host refresh behavior.
    let vilefox = local_bin_dir().join("vilefox");
    let status = Command::new(vilefox).arg("install").status()?;
    if !status.success() {
        bail!("vilefox registration failed with {status}");
    }
    Ok(())
}

fn update_binaries(repository: &str, branch: &str) -> Result<()> {
    let checkout = suite_checkout();
    println!("Fetching {repository} ({branch})...");
    ensure_repo(&checkout, repository, branch)?;

    let arch = host_arch()?;
    let dist = checkout.join("dist").join(arch);
    let version_path = dist.join("VERSION");
    if !version_path.is_file() {
        bail!(
            "no bundled binaries for {arch} at {} — set \"update_mode\": \"source\" in config.json or run pack-dist.sh upstream",
            dist.display()
        );
    }
    let remote = fs::read_to_string(&version_path)
        .with_context(|| format!("reading {}", version_path.display()))?
        .trim()
        .to_string();
    if remote.is_empty() {
        bail!("empty VERSION in {}", dist.display());
    }

    let installed = read_stamp();
    let vile_bin = local_bin_dir().join("vile");
    if vile_bin.is_file()
        && BINS.iter().all(|bin| local_bin_dir().join(bin).is_file())
        && installed.as_deref() == Some(remote.as_str())
    {
        println!("viledesktop: already up to date ({remote}).");
        return Ok(());
    }

    match &installed {
        Some(cur) => println!("viledesktop: {cur} -> {remote} (binaries)"),
        None => println!("viledesktop: installing {remote} (binaries)..."),
    }

    for bin in BINS {
        if !dist.join(bin).is_file() {
            bail!(
                "incomplete dist bundle: missing {}",
                dist.join(bin).display()
            );
        }
    }
    install_suite(&checkout, "binaries", repository, branch)?;
    write_stamp(&remote)?;
    println!("viledesktop updated ({remote}).");
    Ok(())
}

fn update_source(repository: &str, branch: &str) -> Result<()> {
    let checkout = suite_checkout();
    println!("Fetching {repository} ({branch})...");
    ensure_repo(&checkout, repository, branch)?;

    let desktop = checkout.join("viledesktop");
    if !desktop.join("Cargo.toml").is_file() {
        bail!("viledesktop sources missing at {}", desktop.display());
    }
    if !desktop.join("vilefolders/Cargo.toml").is_file() {
        bail!("desktop update source does not contain vilefolders");
    }

    let remote = git_stdout(&checkout, &["rev-parse", "--short=12", "HEAD"])?;
    let installed = read_stamp();
    let vile_bin = local_bin_dir().join("vile");
    if vile_bin.is_file()
        && BINS.iter().all(|bin| local_bin_dir().join(bin).is_file())
        && installed.as_deref() == Some(remote.as_str())
    {
        println!("viledesktop: already up to date ({remote}).");
        return Ok(());
    }

    match &installed {
        Some(cur) => println!("viledesktop: {cur} -> {remote} (source)"),
        None => println!("viledesktop: building {remote}..."),
    }

    install_suite(&checkout, "source", repository, branch)?;
    write_stamp(&remote)?;
    println!("viledesktop updated ({remote}).");
    Ok(())
}
