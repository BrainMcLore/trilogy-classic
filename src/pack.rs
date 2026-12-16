use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
pub type Result<T> = io::Result<T>;
pub type Pack = BTreeMap<usize, Vec<u8>>;
pub const GAMES: [(&str, &str); 3] = [
    ("III", "LibertyCity"),
    ("Vice City", "ViceCity"),
    ("San Andreas", "SanAndreas"),
];
pub fn err(s: impl ToString) -> io::Error {
    io::Error::other(s.to_string())
}
pub fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
#[derive(Debug)]
pub struct Item {
    pub game: usize,
    pub sha: &'static str,
    pub path: &'static str,
}
pub fn catalog() -> Vec<Item> {
    include_str!("../catalog.txt")
        .lines()
        .map(|line| {
            let mut p = line.split('|');
            Item {
                game: p.next().unwrap().parse().unwrap(),
                sha: p.next().unwrap(),
                path: p.next().unwrap(),
            }
        })
        .collect()
}
pub fn game(root: &Path, i: usize) -> PathBuf {
    let dir = format!("GTA {} - The Definitive Edition", GAMES[i].0);
    if root.file_name().is_some_and(|s| s == dir.as_str())
        || root
            .join(format!("Gameface/Binaries/Win64/{}.exe", GAMES[i].1))
            .is_file()
    {
        root.join("Gameface")
    } else {
        root.join(dir).join("Gameface")
    }
}
pub fn installed(root: &Path, i: usize) -> bool {
    let g = game(root, i);
    g.join(format!("Binaries/Win64/{}.exe", GAMES[i].1))
        .is_file()
        && g.join("Content/Paks/pakchunk0-WindowsNoEditor.pak")
            .is_file()
}
pub fn clean(path: &str, bytes: Vec<u8>) -> Vec<u8> {
    if path != "Binaries/Win64/ReShade.ini" {
        return bytes;
    }
    String::from_utf8_lossy(&bytes)
        .replace("\r\n", "\n")
        .split('\n')
        .filter(|s| !s.starts_with("IntermediateCachePath="))
        .collect::<Vec<_>>()
        .join("\n")
        .into_bytes()
}
pub fn scan(root: &Path) -> Result<Pack> {
    let c = catalog();
    let mut map = Pack::new();
    for (i, e) in c.iter().enumerate() {
        let filename = Path::new(e.path).file_name().unwrap();
        let candidates = [
            game(root, e.game).join(e.path),
            root.join("Gameface").join(e.path),
            root.join(e.path),
            root.join(filename),
        ];
        for p in candidates {
            if !p.try_exists()? || fs::metadata(&p)?.len() > LIMIT {
                continue;
            }
            let b = clean(e.path, fs::read(&p)?);
            if hash(&b) == e.sha {
                map.insert(i, b);
                break;
            }
        }
    }
    // A renderer and its configuration are one unit. Individual PAKs are independent.
    for g in 0..3 {
        let ids: Vec<_> = c
            .iter()
            .enumerate()
            .filter(|(_, e)| e.game == g && e.path.starts_with("Binaries/"))
            .map(|(i, _)| i)
            .collect();
        if ids.iter().any(|id| !map.contains_key(id)) {
            for id in ids {
                map.remove(&id);
            }
        }
    }
    if map.is_empty() {
        return Err(err(tr!(
            "Нет совпадений SHA-256. Выберите папку с установленными модами.",
            "No SHA-256 matches. Select a folder containing installed mods."
        )));
    }
    Ok(map)
}
const MAGIC: &[u8] = b"TCMOD01!";
const LIMIT: u64 = 192 * 1024 * 1024;
fn offset(b: &[u8]) -> Result<usize> {
    if !b.ends_with(MAGIC) {
        return Ok(b.len());
    }
    let n = b
        .len()
        .checked_sub(16)
        .ok_or(err(tr!("Повреждён заголовок", "Damaged header")))?;
    let size = u64::from_le_bytes(b[n..n + 8].try_into().unwrap());
    n.checked_sub(size as usize)
        .ok_or(err(tr!("Повреждён размер пакета", "Invalid bundle size")))
}
pub fn encode(base: &[u8], map: &Pack) -> Result<Vec<u8>> {
    let mut out = base[..offset(base)?].to_vec();
    let start = out.len();
    let c = catalog();
    if map.is_empty() {
        return Err(err(tr!("Пустой набор", "Empty bundle")));
    }
    for (&i, data) in map {
        if !c.get(i).is_some_and(|e| hash(data) == e.sha) {
            return Err(err("SHA-256"));
        }
        let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
        z.write_all(data)?;
        let z = z.finish()?;
        out.extend((i as u32).to_le_bytes());
        out.extend((z.len() as u32).to_le_bytes());
        out.extend(z);
    }
    let checksum = Sha256::digest(&out[start..]);
    out.extend(checksum);
    out.extend(((out.len() - start) as u64).to_le_bytes());
    out.extend(MAGIC);
    Ok(out)
}
pub fn decode(b: &[u8]) -> Result<Pack> {
    let start = offset(b)?;
    let mut result = Pack::new();
    if start == b.len() {
        return Ok(result);
    }
    if b.len() - start < 49 {
        return Err(err(tr!("Повреждён пакет", "Damaged bundle")));
    }
    let end = b.len() - 48;
    let mut stream = &b[start..end];
    if Sha256::digest(stream)[..] != b[end..end + 32] {
        return Err(err(tr!(
            "Контрольная сумма пакета не совпала",
            "Bundle checksum mismatch"
        )));
    }
    let c = catalog();
    while !stream.is_empty() {
        let mut buf = [0; 4];
        stream.read_exact(&mut buf)?;
        let i = u32::from_le_bytes(buf) as usize;
        stream.read_exact(&mut buf)?;
        let size = u32::from_le_bytes(buf) as usize;
        let e = c
            .get(i)
            .ok_or(err(tr!("Неизвестный файл", "Unknown file")))?;
        if result.contains_key(&i) || size > stream.len() {
            return Err(err(tr!("Повреждён индекс", "Invalid index")));
        }
        let mut data = Vec::new();
        ZlibDecoder::new(&stream[..size])
            .take(LIMIT + 1)
            .read_to_end(&mut data)?;
        if data.len() as u64 > LIMIT || hash(&data) != e.sha {
            return Err(err(format!("SHA-256: {}", e.path)));
        }
        result.insert(i, data);
        stream = &stream[size..];
    }
    Ok(result)
}
pub fn bundle(dest: &Path, pack: &Pack) -> Result<()> {
    let raw = encode(&fs::read(std::env::current_exe()?)?, pack)?;
    if decode(&raw)? != *pack {
        return Err(err(tr!(
            "Не удалось проверить пакет",
            "Bundle verification failed"
        )));
    }
    let mut f = fs::File::create_new(dest)?;
    f.write_all(&raw)?;
    f.sync_all()
}
