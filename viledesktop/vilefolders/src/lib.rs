use std::ffi::{CString, OsStr};
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use vile_protocol::color_cache_dir;
use vile_protocol::config::FoldersConfig;

const THEME: &str = "VileFolders";
const INDEX: &str = "[Icon Theme]\nName=VileFolders\nComment=Folders colored by VileColors\n\
                     Inherits=Papirus,hicolor\nDirectories=scalable/places\n\n\
                     [scalable/places]\nSize=48\nMinSize=8\nMaxSize=512\n\
                     Type=Scalable\nContext=Places\n";
const TEMPLATE: &str = include_str!("folder.svg");
const TAB: &str = "M1 17V8a4 4 0 0 1 4-4h13l6 6h19a4 4 0 0 1 4 4v3Z";
const FRONT: &str = "M5 14h38a4 4 0 0 1 4 4v22a4 4 0 0 1-4 4H5a4 4 0 0 1-4-4V18a4 4 0 0 1 4-4Z";
const OPEN_BACK: &str = "M1 38V8a4 4 0 0 1 4-4h13l6 6h15a4 4 0 0 1 4 4v24Z";
const OPEN_FRONT: &str =
    "M10 17h34a3 3 0 0 1 3 4l-5 20a4 4 0 0 1-4 3H5a4 4 0 0 1-4-5l5-19a4 4 0 0 1 4-3Z";
const ICONS: &[(&str, &str)] = &[
    ("folder", ""),
    ("inode-directory", ""),
    ("folder-open", ""),
    ("folder-drag-accept", ""),
    ("folder-home", "m17 28 7-6 7 6m-12-1v9h10v-9"),
    ("folder-desktop", "M16 23h16v10H16zm8 10v3m-4 0h8"),
    ("user-home", "m17 28 7-6 7 6m-12-1v9h10v-9"),
    ("user-desktop", "M16 23h16v10H16zm8 10v3m-4 0h8"),
    (
        "folder-documents",
        "M19 22h7l4 4v10H19zm7 0v4h4m-8 4h5m-5 3h5",
    ),
    ("folder-download", "M24 22v10m-5-5 5 5 5-5m-12 7v2h14v-2"),
    ("folder-downloads", "M24 22v10m-5-5 5 5 5-5m-12 7v2h14v-2"),
    (
        "folder-music",
        "M22 34V24l9-2v9m-9 3c0 3-6 3-6 0s6-3 6 0zm9-3c0 3-6 3-6 0s6-3 6 0z",
    ),
    (
        "folder-pictures",
        "M16 23h16v13H16zm0 11 5-5 4 4 3-3 4 4m-5-8h1",
    ),
    ("folder-videos", "M16 23h16v13H16zm6 4 5 3-5 3z"),
    (
        "folder-publicshare",
        "M24 22v5m-7 8v-4h14v4m-7-8v4m-9 4h4m10 0h4",
    ),
    ("folder-templates", "M18 23h12v13H18zm3 4h6m-6 4h6"),
];

#[derive(Deserialize)]
struct CachedPalette {
    colors: std::collections::HashMap<String, String>,
    special: std::collections::HashMap<String, String>,
}

/// Serialize cache exports and manual theme refreshes for this user.
pub fn lock_palette() -> Result<File> {
    let cache = color_cache_dir();
    fs::create_dir_all(&cache)?;
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(cache.with_file_name(".palette.lock"))?;
    loop {
        // The lock is released when the caller drops the file.
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } == 0 {
            return Ok(lock);
        }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error).context("locking the VileColors palette");
        }
    }
}

pub fn apply_cached(config: &FoldersConfig) -> Result<()> {
    let _lock = lock_palette()?;
    let path = color_cache_dir().join("colors.json");
    let palette: CachedPalette = serde_json::from_slice(
        &fs::read(&path).with_context(|| format!("reading {}", path.display()))?,
    )
    .with_context(|| format!("parsing {}", path.display()))?;
    apply(config, |slot| {
        palette
            .colors
            .get(slot)
            .or_else(|| palette.special.get(slot))
            .map(String::as_str)
    })
}

/// Apply selected palette slots while the caller holds the palette lock.
pub fn apply<'a>(config: &FoldersConfig, lookup: impl Fn(&str) -> Option<&'a str>) -> Result<()> {
    let color = |slot: &str| -> Result<&str> {
        if color_index(slot).is_none() && !matches!(slot, "background" | "foreground" | "cursor") {
            bail!("unknown folder palette slot {slot:?}");
        }
        let value = lookup(slot).with_context(|| format!("palette is missing {slot}"))?;
        if value.len() != 7
            || !value.starts_with('#')
            || !value.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        {
            bail!("folder palette slot {slot} needs a #RRGGBB color");
        }
        Ok(value)
    };
    let body = color(&config.body)?;
    let tab = color(&config.tab)?;
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .context("set HOME or an absolute XDG_DATA_HOME")?;
    publish(&data.join("icons"), body, tab)
}

pub fn color_index(slot: &str) -> Option<usize> {
    let suffix = slot.strip_prefix("color")?;
    let index = suffix.parse::<usize>().ok()?;
    (index < 16 && suffix == index.to_string()).then_some(index)
}

fn publish(icons: &Path, body: &str, tab: &str) -> Result<()> {
    let theme = icons.join(THEME);
    let exists = match theme.symlink_metadata() {
        Ok(meta)
            if meta.is_dir()
                && fs::read_to_string(theme.join(".vilefolders"))
                    .as_deref()
                    .ok()
                    == Some("1\n") =>
        {
            true
        }
        Ok(_) => bail!(
            "{} exists and is not managed by VileFolders",
            theme.display()
        ),
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(error).with_context(|| format!("checking {}", theme.display())),
    };
    let mut files = vec![(PathBuf::from("index.theme"), INDEX.to_owned())];
    for (name, glyph) in ICONS {
        let (back, front) = match *name {
            "folder-open" | "folder-drag-accept" => (OPEN_BACK, OPEN_FRONT),
            _ => (TAB, FRONT),
        };
        let svg = TEMPLATE
            .replace("@TAB@", tab)
            .replace("@BODY@", body)
            .replace("@BACK@", back)
            .replace("@FRONT@", front)
            .replace("@GLYPH@", glyph);
        files.push((PathBuf::from(format!("scalable/places/{name}.svg")), svg));
    }
    if exists
        && files.iter().all(|(path, expected)| {
            fs::read_to_string(theme.join(path))
                .as_ref()
                .is_ok_and(|actual| actual == expected)
        })
    {
        return Ok(());
    }

    fs::create_dir_all(icons)?;
    let mut staging = CString::new(icons.join(".vilefolders-XXXXXX").as_os_str().as_bytes())?
        .into_bytes_with_nul();
    // mkdtemp replaces the suffix in this writable, NUL-terminated buffer.
    if unsafe { libc::mkdtemp(staging.as_mut_ptr().cast()) }.is_null() {
        return Err(io::Error::last_os_error()).context("creating a temporary icon theme");
    }
    let path = Path::new(OsStr::from_bytes(&staging[..staging.len() - 1]));
    let result = (|| {
        fs::create_dir_all(path.join("scalable/places"))?;
        for (name, content) in files {
            fs::write(path.join(name), content)?;
        }
        fs::write(path.join(".vilefolders"), "1\n")?;
        let to = CString::new(theme.as_os_str().as_bytes())?;
        let flags = if exists {
            libc::RENAME_EXCHANGE
        } else {
            libc::RENAME_NOREPLACE
        };
        // Both C strings remain valid for the duration of the syscall.
        if unsafe {
            libc::renameat2(
                libc::AT_FDCWD,
                staging.as_ptr().cast(),
                libc::AT_FDCWD,
                to.as_ptr(),
                flags,
            )
        } != 0
        {
            return Err(io::Error::last_os_error())
                .with_context(|| format!("publishing {}", theme.display()));
        }
        Ok(())
    })();
    // After an exchange, this path contains the old generation.
    let _ = fs::remove_dir_all(path);
    result
}
