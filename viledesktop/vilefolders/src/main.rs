use anyhow::{bail, Result};
use vile_protocol::load_config;

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [arg] if arg == "apply" => vilefolders::apply_cached(&load_config()?.folders),
        [arg] if arg == "--help" || arg == "-h" => {
            println!("Usage: vilefolders apply\nGenerate the VileFolders icon theme from the current VileColors cache.");
            Ok(())
        }
        _ => bail!("usage: vilefolders apply"),
    }
}
