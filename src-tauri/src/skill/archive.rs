//! Fetching the skill, comparing it with the installed copy, and placing it.
//!
//! There is exactly one real copy, in `~/.agents/skills/slideflare-slides`.
//! Every agent with a skills directory of its own gets a symlink to it, so an
//! update lands everywhere at once and no agent can be left on a stale copy.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use super::SKILL_NAME;

/// The repo's default branch as a tarball. Served by `codeload`, not the REST
/// API, so it doesn't spend the 60-an-hour anonymous API budget the app
/// update check also needs.
const ARCHIVE_URL: &str = "https://github.com/MeatyAri/slideflare-slides/archive/HEAD.tar.gz";

/// The skill's files: `/`-separated path relative to the skill root, to
/// contents.
pub type Files = BTreeMap<String, Vec<u8>>;

pub async fn download() -> Result<Vec<u8>, String> {
    let res = crate::updater::client()?
        .get(ARCHIVE_URL)
        .send()
        .await
        .map_err(|e| format!("could not download skill: {e}"))?;
    let res = crate::updater::check_status(res)?;
    Ok(res
        .bytes()
        .await
        .map_err(|e| format!("could not read download: {e}"))?
        .to_vec())
}

/// What the `skills` CLI leaves out when it installs or hashes a skill. The
/// comparison skips the same, so a CLI install doesn't look out of date.
fn excluded(name: &str, is_dir: bool) -> bool {
    name == "metadata.json" || (is_dir && matches!(name, ".git" | "__pycache__" | "__pypackages__"))
}

/// CRLF to LF, so a checkout with `autocrlf` compares equal to the archive.
fn normalized(mut bytes: Vec<u8>) -> Vec<u8> {
    if bytes.contains(&0) || !bytes.windows(2).any(|w| w == b"\r\n") {
        return bytes;
    }
    let mut out = Vec::with_capacity(bytes.len());
    let mut iter = bytes.drain(..).peekable();
    while let Some(b) = iter.next() {
        if b == b'\r' && iter.peek() == Some(&b'\n') {
            continue;
        }
        out.push(b);
    }
    out
}

/// Read the skill's files out of a GitHub tarball, dropping the single wrapper
/// directory GitHub puts everything under.
pub fn archive_files(bytes: &[u8]) -> Result<Files, String> {
    let decoder = flate2::read::GzDecoder::new(Cursor::new(bytes));
    let mut archive = tar::Archive::new(decoder);
    let mut files = Files::new();
    let entries = archive
        .entries()
        .map_err(|e| format!("could not read skill archive: {e}"))?;
    for entry in entries {
        let mut entry = entry.map_err(|e| format!("could not read skill archive: {e}"))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry
            .path()
            .map_err(|e| format!("bad path in skill archive: {e}"))?
            .into_owned();
        let parts: Vec<String> = path
            .components()
            .skip(1)
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        if parts.is_empty() {
            continue;
        }
        let last = parts.len() - 1;
        if parts
            .iter()
            .enumerate()
            .any(|(i, part)| excluded(part, i < last))
        {
            continue;
        }
        let mut contents = Vec::new();
        entry
            .read_to_end(&mut contents)
            .map_err(|e| format!("could not read skill archive: {e}"))?;
        files.insert(parts.join("/"), normalized(contents));
    }
    // A download that arrived intact but carries no SKILL.md is not a skill;
    // refuse it rather than replacing a working install with something inert.
    if !files.contains_key("SKILL.md") {
        return Err("downloaded archive contains no SKILL.md".to_string());
    }
    Ok(files)
}

/// Read an installed skill's files, following symlinks.
pub fn dir_files(dir: &Path) -> std::io::Result<Files> {
    fn walk(dir: &Path, prefix: &str, out: &mut Files) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            // `metadata`, not `file_type`: follows links, as an agent would.
            let meta = std::fs::metadata(&path)?;
            if excluded(&name, meta.is_dir()) {
                continue;
            }
            let rel = format!("{prefix}{name}");
            if meta.is_dir() {
                walk(&path, &format!("{rel}/"), out)?;
            } else if meta.is_file() {
                out.insert(rel, normalized(std::fs::read(&path)?));
            }
        }
        Ok(())
    }
    let mut files = Files::new();
    walk(dir, "", &mut files)?;
    Ok(files)
}

/// True when the installed skill at `dir` has exactly the archive's files.
pub fn matches(archive: &Files, dir: &Path) -> bool {
    dir_files(dir).is_ok_and(|local| &local == archive)
}

/// Unpack the tarball into `skill_home`, replacing what was there.
///
/// Unpacks next to the target and then swaps, so a bad download never leaves a
/// half-written skill behind.
pub fn install_home(bytes: &[u8], skill_home: &Path) -> Result<(), String> {
    let dest_root = skill_home
        .parent()
        .ok_or_else(|| "skill directory has no parent".to_string())?;
    std::fs::create_dir_all(dest_root)
        .map_err(|e| format!("could not create {}: {e}", dest_root.display()))?;

    let staging = dest_root.join(format!(".{SKILL_NAME}.new"));
    if staging.exists() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    std::fs::create_dir_all(&staging).map_err(|e| format!("could not create staging dir: {e}"))?;

    let unpacked = unpack_tarball(bytes, &staging).inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&staging);
    })?;

    let result = replace(skill_home, |dest| std::fs::rename(&unpacked, dest));
    let _ = std::fs::remove_dir_all(&staging);
    result.map_err(|e| format!("could not install skill to {}: {e}", skill_home.display()))
}

/// Make `path` a symlink to `target`, replacing whatever is there — an old
/// copy, a link elsewhere, or a dangling link.
pub fn link(path: &Path, target: &Path) -> Result<(), String> {
    if is_link_to(path, target) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("could not create {}: {e}", parent.display()))?;
    }
    replace(path, |dest| symlink_dir(target, dest))
        .map_err(|e| format!("could not link {}: {e}", path.display()))
}

/// Remove `path` only if it is a symlink to `target`: never a real directory,
/// and never a link the user pointed somewhere else.
pub fn unlink(path: &Path, target: &Path) {
    if is_link_to(path, target) {
        remove_path(path);
    }
}

/// True when `path` is a symlink (or junction) resolving to `target`.
pub fn is_link_to(path: &Path, target: &Path) -> bool {
    let is_link = path
        .symlink_metadata()
        .is_ok_and(|m| m.file_type().is_symlink());
    is_link
        && matches!(
            (std::fs::canonicalize(path), std::fs::canonicalize(target)),
            (Ok(a), Ok(b)) if a == b
        )
}

/// Put something new at `dest` via `create`, moving the old entry aside first
/// and back again if `create` fails.
fn replace(dest: &Path, create: impl FnOnce(&Path) -> std::io::Result<()>) -> std::io::Result<()> {
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let backup = dest.with_file_name(format!(".{name}.old"));
    // `symlink_metadata`, not `exists`: a dangling link is still in the way.
    let had_previous = dest.symlink_metadata().is_ok();
    if had_previous {
        remove_path(&backup);
        std::fs::rename(dest, &backup)?;
    }
    match create(dest) {
        Ok(()) => {
            remove_path(&backup);
            Ok(())
        }
        Err(e) => {
            if had_previous {
                let _ = std::fs::rename(&backup, dest);
            }
            Err(e)
        }
    }
}

#[cfg(unix)]
fn symlink_dir(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

/// A real symlink needs Developer Mode or elevation on Windows; a junction
/// does not, and agents follow it the same way.
#[cfg(windows)]
fn symlink_dir(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_dir(target, link).or_else(|_| junction::create(target, link))
}

/// Remove a directory, or a symlink to one, without following the link.
fn remove_path(path: &Path) {
    match path.symlink_metadata() {
        Ok(meta) if meta.is_dir() => {
            let _ = std::fs::remove_dir_all(path);
        }
        Ok(_) => {
            // Windows removes a directory symlink or junction with `remove_dir`.
            if std::fs::remove_file(path).is_err() {
                let _ = std::fs::remove_dir(path);
            }
        }
        Err(_) => {}
    }
}

/// Unpack a gzipped tar into `into`, returning the single top-level directory
/// GitHub wraps its tarballs in.
fn unpack_tarball(bytes: &[u8], into: &Path) -> Result<PathBuf, String> {
    // Validates the contents (SKILL.md present) before touching the disk.
    archive_files(bytes)?;
    let decoder = flate2::read::GzDecoder::new(Cursor::new(bytes));
    tar::Archive::new(decoder)
        .unpack(into)
        .map_err(|e| format!("could not unpack skill archive: {e}"))?;

    let mut entries = std::fs::read_dir(into)
        .map_err(|e| format!("could not read unpacked archive: {e}"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir());

    let root = entries
        .next()
        .ok_or_else(|| "skill archive was empty".to_string())?;
    if entries.next().is_some() {
        return Err("unexpected skill archive layout".to_string());
    }
    Ok(root)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A GitHub-style tarball: one wrapper dir holding `files`.
    pub fn tarball(files: &[(&str, &str)]) -> Vec<u8> {
        let mut tar = tar::Builder::new(Vec::new());
        for (path, body) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(body.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            tar.append_data(&mut header, format!("repo-abc/{path}"), body.as_bytes())
                .unwrap();
        }
        let raw = tar.into_inner().unwrap();
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        std::io::Write::write_all(&mut gz, &raw).unwrap();
        gz.finish().unwrap()
    }

    pub fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sf_skill_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn strips_crlf_only_from_text() {
        assert_eq!(normalized(b"a\r\nb\r\n".to_vec()), b"a\nb\n");
        assert_eq!(normalized(b"a\nb".to_vec()), b"a\nb");
        assert_eq!(normalized(b"\0\r\n".to_vec()), b"\0\r\n");
    }

    #[test]
    fn reads_archive_without_wrapper_or_excluded_files() {
        let bytes = tarball(&[
            ("SKILL.md", "skill"),
            ("references/a.md", "a"),
            ("metadata.json", "{}"),
            ("__pycache__/x.pyc", "x"),
        ]);
        let files = archive_files(&bytes).unwrap();
        let paths: Vec<&str> = files.keys().map(String::as_str).collect();
        assert_eq!(paths, ["SKILL.md", "references/a.md"]);
    }

    #[test]
    fn refuses_archive_without_skill_md() {
        let bytes = tarball(&[("README.md", "x")]);
        assert!(archive_files(&bytes).unwrap_err().contains("no SKILL.md"));
    }

    #[test]
    fn compares_installed_copy_with_archive() {
        let root = scratch("compare");
        let home = root.join(SKILL_NAME);
        let v1 = tarball(&[("SKILL.md", "one"), ("references/a.md", "a")]);
        install_home(&v1, &home).unwrap();
        assert!(matches(&archive_files(&v1).unwrap(), &home));

        // Changed file, added file, and removed file all count as different.
        let changed = tarball(&[("SKILL.md", "two"), ("references/a.md", "a")]);
        let added = tarball(&[("SKILL.md", "one"), ("references/a.md", "a"), ("b", "b")]);
        let removed = tarball(&[("SKILL.md", "one")]);
        for other in [changed, added, removed] {
            assert!(!matches(&archive_files(&other).unwrap(), &home));
        }

        // Line endings alone do not.
        std::fs::write(home.join("SKILL.md"), "one\r\n").unwrap();
        let lf = tarball(&[("SKILL.md", "one\n"), ("references/a.md", "a")]);
        assert!(matches(&archive_files(&lf).unwrap(), &home));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn links_replace_copies_and_unlink_spares_real_dirs() {
        let root = scratch("link");
        let home = root.join("shared").join(SKILL_NAME);
        install_home(&tarball(&[("SKILL.md", "x")]), &home).unwrap();

        // An old copy gets replaced by a link.
        let agent = root.join("claude/skills").join(SKILL_NAME);
        std::fs::create_dir_all(&agent).unwrap();
        std::fs::write(agent.join("SKILL.md"), "old").unwrap();
        link(&agent, &home).unwrap();
        assert!(is_link_to(&agent, &home));
        assert_eq!(
            std::fs::read_to_string(agent.join("SKILL.md")).unwrap(),
            "x"
        );

        // Linking again is a no-op; reinstalling the home keeps the link valid.
        link(&agent, &home).unwrap();
        install_home(&tarball(&[("SKILL.md", "y")]), &home).unwrap();
        assert_eq!(
            std::fs::read_to_string(agent.join("SKILL.md")).unwrap(),
            "y"
        );

        unlink(&agent, &home);
        assert!(agent.symlink_metadata().is_err());

        // A real directory is never removed by `unlink`.
        let real = root.join("goose/skills").join(SKILL_NAME);
        std::fs::create_dir_all(&real).unwrap();
        unlink(&real, &home);
        assert!(real.is_dir());

        let leftovers: Vec<_> = std::fs::read_dir(root.join("claude/skills"))
            .unwrap()
            .filter_map(Result::ok)
            .collect();
        assert!(leftovers.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
