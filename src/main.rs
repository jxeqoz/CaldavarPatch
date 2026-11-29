use std::path::{Path, PathBuf};

use anyhow::{Context, bail, ensure};

const USAGE: &str = "\
usage:
  CaldavarPatch <path to hon_x64.exe> <host:port>    point the client at your server
  CaldavarPatch <path to hon_x64.exe> --restore      put the original hon_x64.exe back

example:
  CaldavarPatch \"C:\\Games\\HoN\\hon_x64.exe\" 203.0.113.10:5555";

struct Patch {
    name: &'static str,
    original: &'static [u8],
    max_length: usize,
    size_pattern: &'static [u8],
    size_offset: usize,
    original_size: u8,
    length_pattern: Option<(&'static [u8], usize)>,
}

// FUN_14000AA50 `0x14000AA50`
// CHost::GetMasterServerAddress `0x1808C2F50`
// CHost::GetMasterServerIP `0x1808C2F70`
const MASTER: Patch = Patch {
    name: "master server",
    original: b"masterserver.naeu.heroesofnewerth.com\0",
    max_length: 37,
    size_pattern: &[
        0x48, 0xC7, 0x84, 0x24, 0xB0, 0x00, 0x00, 0x00, 0x25, 0x00, 0x00, 0x00, 0x48, 0xC7, 0x84, 0x24, 0xB8, 0x00,
        0x00, 0x00, 0x2F, 0x00, 0x00, 0x00,
    ],
    size_offset: 8,
    original_size: 0x25,
    length_pattern: None,
};

// FUN_14000AA50 `0x14000AA50`
// FUN_140003CB0 `0x140003CB0`
// CHost::GetAscensionServerAddress `0x1808C2EA0`
const ASCENSION: Patch = Patch {
    name: "ascension server",
    original: b"client.sea.heroesofnewerth.com\0",
    max_length: 30,
    size_pattern: &[
        0x48, 0xC7, 0x84, 0x24, 0xE8, 0x00, 0x00, 0x00, 0x1E, 0x00, 0x00, 0x00, 0x41, 0xB9, 0x1F, 0x00, 0x00, 0x00,
    ],
    size_offset: 8,
    original_size: 0x1E,
    length_pattern: Some((&[0x45, 0x8D, 0x41, 0xFF, 0x48, 0x8B, 0xD1, 0x48, 0x8B, 0xC8, 0xE8], 3)),
};

fn find_unique(haystack: &[u8], needle: &[u8], what: &str) -> anyhow::Result<usize> {
    let mut found = haystack.windows(needle.len()).enumerate().filter(|(_, window)| *window == needle).map(|(at, _)| at);
    let first = found.next().with_context(|| format!("{what} not found: is this an unpatched 4.10.1 hon_x64.exe?"))?;
    ensure!(found.next().is_none(), "{what} found more than once, refusing to guess");
    Ok(first)
}

fn apply(image: &mut [u8], patch: &Patch, host: &str) -> anyhow::Result<Vec<String>> {
    ensure!(host.len() <= patch.max_length, "{} address is limited to {} characters", patch.name, patch.max_length);
    let mut report = Vec::new();

    let text = find_unique(image, patch.original, &format!("{} string", patch.name))?;
    let field = patch.original.len() - 1;
    image[text..text + field].fill(0);
    image[text..text + host.len()].copy_from_slice(host.as_bytes());
    report.push(format!("{:<17} string  file 0x{text:06X}  \"{host}\"", patch.name));

    let size = find_unique(image, patch.size_pattern, &format!("{} length", patch.name))? + patch.size_offset;
    debug_assert_eq!(image[size], patch.original_size);
    image[size] = host.len() as u8;
    report.push(format!("{:<17} length  file 0x{size:06X}  0x{:02X} -> 0x{:02X}", patch.name, patch.original_size, host.len()));

    if let Some((pattern, offset)) = patch.length_pattern {
        let displacement = find_unique(image, pattern, &format!("{} copy length", patch.name))? + offset;
        let capacity = i32::from(patch.original_size) + 1;
        let value = (host.len() as i32 - capacity) as i8;
        image[displacement] = value as u8;
        report.push(format!(
            "{:<17} copy    file 0x{displacement:06X}  LEA R8D,[R9{:+}] -> length {}",
            patch.name,
            value,
            host.len()
        ));
    }
    Ok(report)
}

fn backup_path(target: &Path) -> PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(".orig");
    PathBuf::from(name)
}

fn main() -> anyhow::Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [target, host] = arguments.as_slice() else { bail!("{USAGE}") };
    let target = Path::new(target);
    let backup = backup_path(target);

    if host == "--restore" {
        ensure!(backup.exists(), "no backup at {}", backup.display());
        std::fs::copy(&backup, target).with_context(|| format!("restoring {}", target.display()))?;
        println!("restored {} from {}", target.display(), backup.display());
        return Ok(());
    }

    ensure!(
        !host.is_empty() && host.bytes().all(|byte| byte.is_ascii_graphic()),
        "the address must be plain ASCII without spaces, e.g. 127.0.0.1:5555"
    );

    let original = if backup.exists() {
        std::fs::read(&backup).with_context(|| format!("reading {}", backup.display()))?
    } else {
        let current = std::fs::read(target).with_context(|| format!("reading {}", target.display()))?;
        find_unique(&current, MASTER.original, "master server string")
            .context("this hon_x64.exe is already patched and has no .orig backup next to it")?;
        std::fs::write(&backup, &current).with_context(|| format!("writing {}", backup.display()))?;
        println!("backup   {}", backup.display());
        current
    };

    let mut image = original.clone();
    let mut report = apply(&mut image, &MASTER, host)?;
    report.extend(apply(&mut image, &ASCENSION, host)?);
    std::fs::write(target, &image).with_context(|| format!("writing {} (is the game still running?)", target.display()))?;

    for line in report {
        println!("patched  {line}");
    }
    println!("done     {} now uses {host}", target.display());
    Ok(())
}
