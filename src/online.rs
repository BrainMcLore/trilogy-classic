use crate::pack::*;
use serde_json::Value;
use std::{
    fs,
    io::{Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::Instant,
};

pub const GROUPS: [(&str, usize, usize, u32); 17] = [
    ("ReShade + REST", 0, 16, 0),
    ("Menu Sounds", 16, 17, 105),
    ("TrilogyGFX", 17, 18, 992),
    ("Claude", 18, 19, 52),
    ("Radar Disc", 19, 20, 686),
    ("Radar Icons PS2", 20, 21, 686),
    ("Classic Renderer", 21, 28, 1131),
    ("Menu Sounds", 28, 29, 65),
    ("Tommy", 29, 30, 788),
    ("Radar Icons", 30, 31, 686),
    ("Blue Path", 31, 32, 686),
    ("SkyGfxDE + ASI", 32, 37, 0),
    ("Menu Sounds", 37, 38, 105),
    ("Casino Decorations", 38, 39, 957),
    ("PS2 Restorations", 39, 40, 977),
    ("Radar Icons", 40, 41, 686),
    ("Red Path", 41, 42, 686),
];
pub type Progress = Arc<Mutex<(f32, String)>>;
pub struct Library {
    pub open: bool,
    pub folder: PathBuf,
    pub key: String,
    pub enabled: [bool; 17],
    pub progress: Progress,
    pub report: String,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            open: false,
            folder: PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default())
                .join("Downloads"),
            key: String::new(),
            enabled: [true; 17],
            progress: Default::default(),
            report: String::new(),
        }
    }
}
struct Source {
    id: usize,
    nexus: u32,
    time: u64,
    size: u64,
    sha: &'static str,
    member: &'static str,
}
fn sources() -> Vec<Source> {
    include_str!("../sources.txt")
        .lines()
        .map(|line| {
            let p: Vec<_> = line.split('|').collect();
            Source {
                id: p[0].parse().unwrap(),
                nexus: p[1].parse().unwrap(),
                time: p[2].parse().unwrap(),
                size: p[3].parse().unwrap(),
                sha: p[4],
                member: p[5],
            }
        })
        .collect()
}
fn system(name: &str) -> Command {
    let mut c = Command::new(
        PathBuf::from(std::env::var_os("SystemRoot").unwrap())
            .join("System32")
            .join(name),
    );
    c.creation_flags(0x08000000);
    c.stderr(Stdio::null());
    c
}
fn transfer(
    url: &str,
    key: &str,
    limit: u64,
    progress: Option<(&Progress, f32, &str)>,
) -> Result<Vec<u8>> {
    if !url.starts_with("https://")
        || url
            .bytes()
            .any(|b| !(33..=126).contains(&b) || matches!(b, b'"' | b'\\'))
    {
        return Err(err("URL"));
    }
    let mut c = system("curl.exe");
    c.args([
        "-q",
        "--silent",
        "--fail",
        "--globoff",
        "--proto",
        "=https",
        "--connect-timeout",
        "12",
        "--max-time",
        "120",
        "--max-filesize",
        &limit.to_string(),
        "--config",
        "-",
    ]);
    let mut config = format!("url = \"{url}\"\n");
    if key.is_empty() {
        c.args(["--location", "--max-redirs", "6"]);
    } else {
        if !url.starts_with("https://api.nexusmods.com/v1/")
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.=".contains(&b))
        {
            return Err(err("API key"));
        }
        config.push_str(&format!("header = \"apikey: {key}\"\nheader = \"Application-Name: Trilogy Classic\"\nheader = \"Application-Version: 1.1.0\"\n"));
    }
    let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    child.stdin.take().unwrap().write_all(config.as_bytes())?;
    let mut out = child.stdout.take().unwrap();
    let start = Instant::now();
    let mut data = vec![];
    let mut buf = [0; 65536];
    loop {
        let n = out.read(&mut buf)?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        if data.len() as u64 > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(err("Size"));
        }
        if let Some((p, ratio, name)) = progress {
            let mb = data.len() as f32 / 1048576.;
            *p.lock().unwrap() = (
                ratio,
                format!(
                    "{name}   {mb:.1} / {:.1} MiB   ·   {:.1} MiB/s",
                    limit as f32 / 1048576.,
                    mb / start.elapsed().as_secs_f32().max(0.01)
                ),
            );
        }
    }
    if !child.wait()?.success() {
        return Err(err(tr!("Ошибка загрузки", "Download failed")));
    }
    Ok(data)
}
fn api(path: &str, key: &str) -> Result<Value> {
    let bytes = transfer(
        &format!("https://api.nexusmods.com/v1/{path}.json"),
        key,
        4_000_000,
        None,
    )?;
    Ok(serde_json::from_slice(&bytes)?)
}
fn link(s: &Source, key: &str) -> Result<String> {
    if s.nexus == 0 {
        return Ok(if s.id == 36 {
            "https://github.com/ThirteenAG/Ultimate-ASI-Loader/releases/download/v10.1.3/Ultimate-ASI-Loader_x64.zip"
        } else {
            "https://github.com/RAZORRZR0/SkyGfxDE/releases/download/v1.2.6/SkyGfxDE-v1.2.6.zip"
        }
        .into());
    }
    if key.is_empty() {
        return Err(err("Nexus"));
    }
    let root = format!("games/grandtheftautothetrilogy/mods/{}/files", s.nexus);
    let files = api(&root, key)?;
    let id = nexus_id(&files, s).ok_or(err("Nexus version"))?;
    let links = api(&format!("{root}/{id}/download_link"), key)?;
    links[0]["URI"]
        .as_str()
        .map(String::from)
        .ok_or(err("Nexus CDN"))
}
fn nexus_id(files: &Value, s: &Source) -> Option<u64> {
    files["files"]
        .as_array()
        .and_then(|a| {
            a.iter().find(|f| {
                if s.nexus == 1131 {
                    f["version"]
                        .as_str()
                        .is_some_and(|v| v.trim_start_matches('v') == "0.3.1")
                        && f["file_name"]
                            .as_str()
                            .is_some_and(|n| n.to_lowercase().contains("classicrenderer"))
                } else {
                    f["uploaded_timestamp"].as_u64() == Some(s.time)
                        || f["file_name"]
                            .as_str()
                            .is_some_and(|n| n.contains(&s.time.to_string()))
                }
            })
        })
        .and_then(|f| f["file_id"].as_u64())
}
fn extract(path: &Path, s: &Source) -> Result<Vec<u8>> {
    let mut child = system("tar.exe")
        .arg("-xOf")
        .arg(path)
        .args(["--", s.member])
        .stdout(Stdio::piped())
        .spawn()?;
    let mut bytes = vec![];
    child
        .stdout
        .take()
        .unwrap()
        .take(256 * 1024 * 1024)
        .read_to_end(&mut bytes)?;
    if !child.wait()?.success() {
        return Err(err("tar.exe"));
    }
    let item = &catalog()[s.id];
    if s.id == 26 {
        bytes = String::from_utf8_lossy(&bytes)
            .replace("Preset=ClassicPlus", "Preset=ClassicPS2")
            .into_bytes()
    }
    if hash(&bytes) != item.sha {
        return Err(err("SHA-256"));
    }
    Ok(bytes)
}
fn archive(
    s: &Source,
    folder: &Path,
    cache: &Path,
    key: &str,
    progress: (&Progress, f32, &str),
) -> Result<PathBuf> {
    let target = cache.join(s.sha);
    if fs::metadata(&target).is_ok_and(|m| m.len() == s.size) && hash(&fs::read(&target)?) == s.sha
    {
        return Ok(target);
    }
    let mut data = None;
    if let Ok(files) = fs::read_dir(folder) {
        for f in files.flatten() {
            if !f.file_type().is_ok_and(|t| t.is_file())
                || !f.metadata().is_ok_and(|m| m.len() == s.size)
            {
                continue;
            }
            let path = f.path();
            if !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("zip") || e.eq_ignore_ascii_case("rar"))
            {
                continue;
            }
            if let Ok(b) = fs::read(path) {
                if hash(&b) == s.sha {
                    data = Some(b);
                    break;
                }
            }
        }
    }
    let b = match data {
        Some(b) => b,
        None => transfer(&link(s, key)?, "", s.size, Some(progress))?,
    };
    if hash(&b) != s.sha {
        return Err(err("SHA-256"));
    }
    let temp = cache.join(format!("{}-{}.tmp", s.sha, std::process::id()));
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temp)?
        .write_all(&b)?;
    fs::rename(temp, &target)?;
    Ok(target)
}
pub fn collect(
    base: &Pack,
    enabled: [bool; 17],
    folder: PathBuf,
    key: String,
    p: Progress,
) -> Result<(Pack, String)> {
    let cache = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(err("LOCALAPPDATA"))?)
        .join("TrilogyClassic/cache-v1");
    fs::create_dir_all(&cache)?;
    let mut notes = vec![];
    let key = key.trim();
    let premium = if key.is_empty() {
        false
    } else {
        match api("users/validate", key) {
            Ok(v) if v["is_premium"] == true => true,
            Ok(_) => {
                notes.push("Nexus Free".to_owned());
                false
            }
            Err(_) => {
                notes.push(
                    tr!(
                        "Проверьте ключ Nexus или сеть",
                        "Check Nexus key or network"
                    )
                    .to_owned(),
                );
                false
            }
        }
    };
    let mut pack = Pack::new();
    let src = sources();
    let cat = catalog();
    let total = enabled.iter().filter(|&&b| b).count().max(1);
    let mut done = 0;
    for (i, (name, start, end, _)) in GROUPS.iter().copied().enumerate() {
        if !enabled[i] {
            continue;
        }
        let label = format!("{} · {name}", GAMES[cat[start].game].0);
        let ratio = done as f32 / total as f32;
        *p.lock().unwrap() = (ratio, format!("{}/{}  {}", done + 1, total, label));
        done += 1;
        let group = (|| -> Result<Pack> {
            let mut files = Pack::new();
            for id in start..end {
                let b = if let Some(b) = base.get(&id) {
                    b.clone()
                } else {
                    let s = src
                        .iter()
                        .find(|s| s.id == id)
                        .ok_or(err(tr!("локальный профиль", "local profile")))?;
                    let path = archive(
                        s,
                        &folder,
                        &cache,
                        if premium { key } else { "" },
                        (&p, ratio, &label),
                    )?;
                    extract(&path, s)?
                };
                files.insert(id, b);
            }
            Ok(files)
        })();
        match group {
            Ok(g) => pack.extend(g),
            Err(e) => notes.push(format!("{label} ({e})")),
        }
    }
    Ok((pack, notes.join(" · ")))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nexus_versions() {
        let src = sources();
        let radar = src.iter().find(|s| s.id == 19).unwrap();
        let classic = src.iter().find(|s| s.id == 21).unwrap();
        let files = serde_json::json!({"files":[
 {"file_id":1,"file_name":"ClassicRenderer.zip","version":"0.4"},
 {"file_id":2,"file_name":"ClassicRenderer.zip","version":"0.3.1"},
 {"file_id":3,"uploaded_timestamp":radar.time}]});
        assert_eq!(nexus_id(&files, radar), Some(3));
        assert_eq!(nexus_id(&files, classic), Some(2));
        assert_eq!(nexus_id(&files, &src[0]), None);
    }
    #[test]
    fn coverage() {
        let mut next = 0;
        for (_, a, b, n) in GROUPS {
            assert_eq!(a, next);
            next = b;
            for id in a.max(16)..b {
                let src = sources();
                let s = src.iter().find(|s| s.id == id).unwrap();
                assert_eq!(n, s.nexus);
                assert_eq!(s.sha.len(), 64);
            }
        }
        assert_eq!(next, catalog().len());
        assert!(transfer("https://example.org", "test", 1, None).is_err());
    }
    #[test]
    #[ignore]
    fn online_roundtrip() {
        let lib = Library::default();
        let (p, r) = collect(
            &Pack::new(),
            lib.enabled,
            lib.folder.clone(),
            String::new(),
            lib.progress.clone(),
        )
        .unwrap();
        assert_eq!(p.len(), 26, "{r}");
        assert_eq!(decode(&encode(b"test", &p).unwrap()).unwrap(), p);
        let mut one = [false; 17];
        one[6] = true;
        let (vc, notes) =
            collect(&p, one, PathBuf::new(), String::new(), lib.progress.clone()).unwrap();
        assert!(notes.is_empty());
        assert_eq!(
            vc.keys().copied().collect::<Vec<_>>(),
            (21..28).collect::<Vec<_>>()
        );
        let mut flags = [false; 17];
        flags[11] = true;
        let (cached, _) = collect(
            &Pack::new(),
            flags,
            PathBuf::new(),
            String::new(),
            lib.progress,
        )
        .unwrap();
        assert_eq!(cached.len(), 5);
    }
}
