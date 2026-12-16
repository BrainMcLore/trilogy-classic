use crate::pack::*;
use serde::{Deserialize, Serialize};
use std::os::windows::{fs::MetadataExt, process::CommandExt};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};
#[derive(Serialize, Deserialize)]
struct Change {
    id: usize,
    old: Option<String>,
    new: String,
}
fn safe(root: &Path, path: &Path) -> Result<()> {
    for dir in path.ancestors() {
        if dir == root {
            return Ok(());
        }
        match fs::symlink_metadata(dir) {
            Ok(m) if m.file_attributes() & 0x400 != 0 => {
                return Err(err(localized!(
                    "Ссылка: {}",
                    "Link detected: {}",
                    dir.display()
                )))
            }
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Err(err(tr!(
        "Путь вне каталога",
        "Path outside the game folder"
    )))
}
fn target(g: &Path, e: &Item) -> Result<PathBuf> {
    let p = g.join(e.path);
    safe(g, &p)?;
    Ok(p)
}
fn check(root: &Path, i: usize) -> Result<PathBuf> {
    if !installed(root, i) {
        return Err(err(localized!(
            "Не найдена GTA {}",
            "GTA {} not found",
            GAMES[i].0
        )));
    }
    let g = game(root, i);
    safe(root, &g)?;
    let exe = format!("{}.exe", GAMES[i].1);
    let tasks = Command::new(
        std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .ok_or(err("Windows"))?
            .join("System32/tasklist.exe"),
    )
    .creation_flags(0x08000000)
    .args(["/NH", "/FO", "CSV", "/FI", &format!("IMAGENAME eq {exe}")])
    .output()?;
    if !tasks.status.success()
        || String::from_utf8_lossy(&tasks.stdout)
            .to_lowercase()
            .contains(&exe.to_lowercase())
    {
        return Err(err(localized!(
            "Закройте GTA {} и повторите",
            "Close GTA {} and try again",
            GAMES[i].0
        )));
    }
    Ok(g)
}
fn backup(g: &Path) -> PathBuf {
    g.join(".trilogy-classic-v1")
}
pub fn has_backup(root: &Path, i: usize) -> bool {
    backup(&game(root, i)).join("changes.json").is_file()
}
fn sum(p: &Path) -> Result<Option<String>> {
    if p.try_exists()? {
        Ok(Some(hash(&fs::read(p)?)))
    } else {
        Ok(None)
    }
}
fn write_new(p: &Path, b: &[u8]) -> Result<()> {
    fs::create_dir_all(p.parent().unwrap())?;
    let mut f = fs::File::create_new(p)?;
    if let Err(e) = f.write_all(b).and_then(|_| f.sync_all()) {
        drop(f);
        let _ = fs::remove_file(p);
        return Err(e);
    }
    Ok(())
}
fn apply(g: &Path, i: usize, map: &Pack) -> Result<usize> {
    let c = catalog();
    let dir = backup(g);
    safe(g, &dir)?;
    let mut list = Vec::new();
    for (&id, b) in map {
        let e = c.get(id).ok_or(err(tr!("Индекс", "Invalid index")))?;
        if e.game != i {
            continue;
        }
        if hash(b) != e.sha {
            return Err(err(e.path));
        }
        let p = target(g, e)?;
        let old = sum(&p)?;
        if old.as_deref() == Some(e.sha)
            || (e.path.ends_with("/ReShade.ini")
                && p.is_file()
                && clean(e.path, fs::read(&p)?) == *b)
        {
            continue;
        }
        list.push(Change {
            id,
            old,
            new: e.sha.to_string(),
        });
    }
    if list.is_empty() {
        return Ok(0);
    }
    if dir.try_exists()? {
        return Err(err(tr!(
            "Уже есть резервная копия. Сначала выполните откат.",
            "Backup already exists. Roll back first."
        )));
    }
    fs::create_dir(&dir)?;
    let manifest = dir.join("changes.json");
    write_new(&manifest, &serde_json::to_vec_pretty(&list)?)?;
    let result = (|| -> Result<()> {
        for v in &list {
            let p = target(g, &c[v.id])?;
            if sum(&p)? != v.old {
                return Err(err(tr!(
                    "Файл изменился во время установки",
                    "File changed during installation"
                )));
            }
            if v.old.is_some() {
                fs::rename(&p, dir.join(v.id.to_string()))?
            }
            write_new(&p, &map[&v.id])?;
            if sum(&p)?.as_ref() != Some(&v.new) {
                return Err(err(tr!("Ошибка записи", "Write failed")));
            }
        }
        Ok(())
    })();
    if let Err(e) = result {
        undo(g, i)?;
        return Err(e);
    }
    Ok(list.len())
}
fn undo(g: &Path, i: usize) -> Result<usize> {
    let c = catalog();
    let dir = backup(g);
    let manifest = dir.join("changes.json");
    safe(g, &manifest)?;
    let list: Vec<Change> = serde_json::from_slice(&fs::read(&manifest)?)?;
    let mut plan = Vec::new();
    for v in list {
        let e = c
            .get(v.id)
            .filter(|e| e.game == i && e.sha == v.new)
            .ok_or(err(tr!("Неверная копия", "Invalid backup")))?;
        let p = target(g, e)?;
        let saved = dir.join(v.id.to_string());
        safe(g, &saved)?;
        let state = sum(&p)?;
        if state == v.old && !saved.try_exists()? {
            continue;
        }
        if sum(&saved)? != v.old {
            return Err(err(localized!(
                "Нарушена целостность копии {}",
                "Backup integrity check failed for {}",
                e.path
            )));
        }
        if state.is_some() && state.as_ref() != Some(&v.new) && !e.path.ends_with(".ini") {
            return Err(err(localized!(
                "Изменён файл {}. Сохраните его отдельно перед откатом.",
                "File changed: {}. Save a separate copy before rollback.",
                e.path
            )));
        }
        plan.push((p, saved, v.old.is_some(), state.is_some()));
    }
    // Preserve even rewritten configuration files outside the game's load paths.
    let archive = g.join(format!(
        ".trilogy-history-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&archive)?;
    for (p, saved, old, exists) in &plan {
        if *exists {
            fs::rename(p, archive.join(saved.file_name().unwrap()))?
        }
        if *old {
            fs::rename(saved, p)?
        }
    }
    fs::rename(&manifest, archive.join("changes.json"))?;
    fs::remove_dir(dir)?;
    Ok(plan.len())
}
pub fn run(root: &Path, i: usize, pack: &Pack, action: usize) -> Result<String> {
    let g = check(root, i)?;
    if action == 2 {
        return Ok(localized!(
            "Откат: {} файлов",
            "Rolled back {} files",
            undo(&g, i)?
        ));
    }
    let c = catalog();
    let ids: Vec<_> = pack.keys().filter(|&&id| c[id].game == i).collect();
    if ids.is_empty() {
        return Err(err(tr!(
            "Нет модов для этой игры",
            "No mods available for this game"
        )));
    }
    if action == 0 {
        let mut diff = vec![];
        for &id in &ids {
            let e = &c[*id];
            let p = target(&g, e)?;
            if !p.is_file() || hash(&clean(e.path, fs::read(&p)?)) != e.sha {
                diff.push(e.path)
            }
        }
        return Ok(if diff.is_empty() {
            localized!(
                "SHA-256 совпадает · {} файлов",
                "SHA-256 verified · {} files",
                ids.len()
            )
        } else {
            localized!(
                "Отличаются или отсутствуют: {} из {} · {}",
                "Missing or modified: {} of {} · {}",
                diff.len(),
                ids.len(),
                diff[0]
            )
        });
    }
    Ok(localized!(
        "Установлено: {} · всего в наборе: {}",
        "Installed: {} · files in set: {}",
        apply(&g, i, pack)?,
        ids.len()
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_catalog() {
        let c = catalog();
        assert_eq!(c.len(), 42);
        for e in c {
            assert!(!e.path.contains(".."));
            assert!(!e.path.contains(':'));
            assert!(!e.path.to_lowercase().contains("wuzvoice"));
            assert!(!e.path.ends_with(".exe"));
            assert!(!e.path.contains("gtaDE-FOG"));
            assert_eq!(e.sha.len(), 64)
        }
    }
    #[test]
    fn reject_corruption() {
        assert!(decode(b"TCMOD01!").is_err());
        assert!(decode(b"test").unwrap().is_empty());
        assert!(encode(b"", &Pack::from([(0, vec![42])])).is_err())
    }
}
#[cfg(test)]
mod integration {
    use super::*;
    #[test]
    fn catalog_blocks_traversal_and_duplicates() {
        let mut paths = std::collections::BTreeSet::new();
        for e in catalog() {
            assert!(Path::new(e.path)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_))));
            assert!(paths.insert((e.game, e.path.to_lowercase())));
            assert!(e.sha.len() == 64 && e.sha.chars().all(|x| x.is_ascii_hexdigit()));
        }
    }
    #[test]
    fn remove_local_cache_only() {
        assert_eq!(
            clean(
                "Binaries/Win64/ReShade.ini",
                b"[GENERAL]\r\nIntermediateCachePath=C:\\Private\r\nPresetPath=.\\A.ini\r\n"
                    .to_vec()
            ),
            b"[GENERAL]\nPresetPath=.\\A.ini\n"
        );
    }
    #[test]
    fn repeated_restores_preserve_unmanaged_files() {
        let d = std::env::temp_dir().join(format!("tc-test-{}", std::process::id()));
        fs::create_dir(&d).unwrap();
        let c = catalog();
        let e = &c[1];
        let f = d.join(e.path);
        write_new(&f, b"edited settings").unwrap();
        let saved = backup(&d);
        write_new(&saved.join("1"), b"before").unwrap();
        let m = vec![Change {
            id: 1,
            old: Some(hash(b"before")),
            new: e.sha.into(),
        }];
        write_new(
            &saved.join("changes.json"),
            &serde_json::to_vec(&m).unwrap(),
        )
        .unwrap();
        assert!(undo(&d, 2).is_err());
        assert_eq!(undo(&d, 0).unwrap(), 1);
        assert!(undo(&d, 0).is_err());
        assert_eq!(fs::read(f).unwrap(), b"before");
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    #[ignore = "requires local mod files"]
    fn full_roundtrip() {
        let src = PathBuf::from(std::env::var_os("TC_SOURCE").unwrap());
        let pack = scan(&src).unwrap();
        assert_eq!(pack.len(), 42);
        let mut raw = encode(b"example", &pack).unwrap();
        assert_eq!(decode(&raw).unwrap(), pack);
        raw[10] ^= 1;
        assert!(decode(&raw).is_err());
        let root = std::env::temp_dir().join(format!("tc-roundtrip-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let c = catalog();
        for i in 0..3 {
            let g = game(&root, i);
            let one = c.iter().find(|e| e.game == i).unwrap();
            let f = g.join(one.path);
            write_new(&f, b"original").unwrap();
            let voice = g.join("Content/Paks/~mods/voice.pak");
            write_new(&voice, b"not a mod").unwrap();
            let count = c.iter().filter(|e| e.game == i).count();
            assert_eq!(apply(&g, i, &pack).unwrap(), count);
            assert_eq!(apply(&g, i, &pack).unwrap(), 0);
            assert_eq!(undo(&g, i).unwrap(), count);
            assert_eq!(fs::read(f).unwrap(), b"original");
            assert_eq!(fs::read(voice).unwrap(), b"not a mod");
        }
        fs::remove_dir_all(root).unwrap();
    }
}
