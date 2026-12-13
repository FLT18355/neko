use lofty::config::{ParseOptions, WriteOptions};
use lofty::prelude::*;
use lofty::probe::Probe;
use lofty::tag::{ItemKey, Tag};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "m4a", "aac", "ogg", "opus", "wav", "wma", "ape", "alac", "aiff", "aif", "mka",
    "webm", "mp4",
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub year: u32,
    pub track: u32,
    pub duration: f64,
}

impl Meta {
    /// 同名专辑按歌手分开，避免不同歌手的《精选》混在一起。
    pub fn album_key(&self) -> String {
        format!("{}\u{1f}{}", self.artist, self.album)
    }

    pub fn album_label(&self) -> String {
        if self.artist == "未知歌手" || self.artist.is_empty() {
            self.album.clone()
        } else {
            format!("{} · {}", self.album, self.artist)
        }
    }
}

#[derive(Clone, Debug)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub modified: u64,
    pub meta: Meta,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct IndexEntry {
    modified: u64,
    size: u64,
    meta: Meta,
}

/// 标签读取缓存。首次扫描读文件，之后按修改时间和大小复用。
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Index {
    entries: HashMap<String, IndexEntry>,
}

pub fn index_path() -> PathBuf {
    crate::cache::cache_path().with_file_name("index.json")
}

impl Index {
    pub fn load() -> Self {
        let Ok(text) = fs::read_to_string(index_path()) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        let path = index_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, serde_json::to_string(self)?)
    }
}

pub(crate) fn is_audio_ext(ext: &str) -> bool {
    AUDIO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str())
}

pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(is_audio_ext)
        .unwrap_or(false)
}

pub fn scan_dirs(dirs: &[PathBuf], index: &mut Index) -> Vec<Track> {
    let mut tracks = Vec::new();
    let mut seen = HashSet::new();
    for dir in dirs {
        walk(dir, index, &mut tracks, &mut seen);
    }
    // 只清理本次扫描根目录内的失效条目，避免 `neko cli 某个目录` 清空整个索引。
    index.entries.retain(|path, _| {
        seen.contains(path) || !dirs.iter().any(|root| Path::new(path).starts_with(root))
    });
    tracks
}

fn walk(dir: &Path, index: &mut Index, out: &mut Vec<Track>, seen: &mut HashSet<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            walk(&path, index, out, seen);
        } else if kind.is_file() && is_audio(&path) {
            let key = path.to_string_lossy().to_string();
            if !seen.insert(key.clone()) {
                continue;
            }
            let metadata = entry.metadata().ok();
            let modified = metadata
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
            let meta = match index.entries.get(&key) {
                // 旧缓存里 m4a 的时长是 0，遇到就重读一次，顺手把结果补上喵~
                Some(cached)
                    if cached.modified == modified
                        && cached.size == size
                        && cached.meta.duration > 0.0 =>
                {
                    cached.meta.clone()
                }
                _ => {
                    let meta = read_meta(&path);
                    index.entries.insert(
                        key,
                        IndexEntry {
                            modified,
                            size,
                            meta: meta.clone(),
                        },
                    );
                    meta
                }
            };
            out.push(Track {
                path,
                title: meta.title.clone(),
                modified,
                meta,
            });
        }
    }
}

fn read_meta(path: &Path) -> Meta {
    let mut meta = Meta::default();
    let parsed = Probe::open(path).and_then(|probe| {
        probe
            .options(ParseOptions::new().read_cover_art(false))
            .read()
    });
    if let Ok(tagged) = parsed {
        let props = tagged.properties();
        meta.duration = props.duration().as_secs_f64();
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            meta.title = tag
                .title()
                .map(|value| value.into_owned())
                .unwrap_or_default();
            meta.artist = tag
                .artist()
                .map(|value| value.into_owned())
                .unwrap_or_default();
            meta.album = tag
                .album()
                .map(|value| value.into_owned())
                .unwrap_or_default();
            meta.genre = tag
                .genre()
                .map(|value| value.into_owned())
                .unwrap_or_default();
            meta.year = tag.date().map(|date| u32::from(date.year)).unwrap_or(0);
            meta.track = tag.track().unwrap_or(0);
        }
    }
    if meta.duration <= 0.0 {
        // lofty 对部分 m4a 读不出时长，手动解一下 mvhd 头喵~
        meta.duration = mp4_duration(path).unwrap_or(0.0);
    }
    if meta.title.trim().is_empty() {
        meta.title = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());
    }
    if meta.artist.trim().is_empty() {
        meta.artist = "未知歌手".into();
    }
    if meta.album.trim().is_empty() {
        meta.album = path
            .parent()
            .and_then(|parent| parent.file_name())
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "未知专辑".into());
    }
    if meta.genre.trim().is_empty() {
        meta.genre = "未分类".into();
    }
    meta
}

/// 把标题写进音频标签；格式不支持时返回错误，调用方仍可只改文件名。
pub fn write_title(path: &Path, title: &str) -> Result<(), String> {
    let mut tagged = Probe::open(path)
        .and_then(|probe| probe.read())
        .map_err(|err| format!("{err}"))?;
    if tagged.primary_tag().is_none() {
        tagged.insert_tag(Tag::new(tagged.file_type().primary_tag_type()));
    }
    if let Some(tag) = tagged.primary_tag_mut() {
        tag.insert_text(ItemKey::TrackTitle, title.to_string());
    }
    tagged
        .save_to_path(path, WriteOptions::default())
        .map_err(|err| format!("{err}"))
}

pub fn sort_tracks(tracks: &mut [Track], mode: &str) {
    match mode {
        "path" => tracks.sort_by_key(|t| t.path.to_string_lossy().to_lowercase()),
        "modified" => tracks.sort_by_key(|track| std::cmp::Reverse(track.modified)),
        _ => tracks.sort_by_key(|t| t.title.to_lowercase()),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub key: String,
    pub label: String,
    pub count: usize,
    pub duration: f64,
}

/// 按专辑 / 歌手 / 流派分组，按名称排序。
pub fn groups(tracks: &[Track], by: &str) -> Vec<Group> {
    let mut map: BTreeMap<String, (String, usize, f64)> = BTreeMap::new();
    for track in tracks {
        let (key, label) = match by {
            "artist" => (track.meta.artist.clone(), track.meta.artist.clone()),
            "genre" => (track.meta.genre.clone(), track.meta.genre.clone()),
            _ => (track.meta.album_key(), track.meta.album_label()),
        };
        let entry = map.entry(key).or_insert((label, 0, 0.0));
        entry.1 += 1;
        entry.2 += track.meta.duration;
    }
    map.into_iter()
        .map(|(key, (label, count, duration))| Group {
            key,
            label,
            count,
            duration,
        })
        .collect()
}

/// 智能电台的相似度：同歌手、同专辑、同流派、年代和时长越接近越高。
pub fn similarity(a: &Track, b: &Track) -> f64 {
    let mut score = 0.0;
    if a.meta.artist == b.meta.artist && a.meta.artist != "未知歌手" {
        score += 5.0;
    }
    if a.meta.album_key() == b.meta.album_key() && a.meta.album != "未知专辑" {
        score += 3.0;
    }
    if a.meta.genre == b.meta.genre && a.meta.genre != "未分类" {
        score += 1.5;
    }
    if a.meta.year > 0 && b.meta.year > 0 {
        let diff = a.meta.year.abs_diff(b.meta.year) as f64;
        score += (2.0 - diff * 0.4).max(0.0);
    }
    if a.meta.duration > 0.0 && b.meta.duration > 0.0 {
        let diff = (a.meta.duration - b.meta.duration).abs();
        if diff <= 30.0 {
            score += 0.6;
        } else if diff <= 90.0 {
            score += 0.2;
        }
    }
    score
}

pub fn write_m3u(path: &Path, tracks: &[Track]) -> io::Result<()> {
    let mut text = String::from("#EXTM3U\n");
    for track in tracks {
        text.push_str(&track.path.to_string_lossy());
        text.push('\n');
    }
    fs::write(path, text)
}

pub fn duration_text(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "--:--".into();
    }
    let total = seconds as u64;
    let (h, m, s) = (total / 3600, total % 3600 / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// 曲目时长：不知道时显示 --:--，而不是误导人的 00:00 喵~
pub fn track_duration(seconds: f64) -> String {
    if seconds > 0.0 {
        duration_text(seconds)
    } else {
        "--:--".into()
    }
}

pub fn human_duration(seconds: f64) -> String {
    let total = seconds.max(0.0) as u64;
    if total >= 3600 {
        format!("{} 小时 {} 分", total / 3600, total % 3600 / 60)
    } else if total >= 60 {
        format!("{} 分 {} 秒", total / 60, total % 60)
    } else {
        format!("{total} 秒")
    }
}

/// 目录相对于哪个音乐根目录：取最长的匹配根，避免嵌套目录归组到父级。
pub fn relative_folder(path: &Path, roots: &[PathBuf]) -> String {
    let Some(parent) = path.parent() else {
        return String::new();
    };
    roots
        .iter()
        .filter(|root| parent.starts_with(root))
        .max_by_key(|root| root.as_os_str().len())
        .and_then(|root| parent.strip_prefix(root).ok())
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default()
}

pub fn folders(tracks: &[Track], roots: &[PathBuf]) -> Vec<(String, usize)> {
    let mut map: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for track in tracks {
        *map.entry(relative_folder(&track.path, roots)).or_insert(0) += 1;
    }
    map.into_iter().collect()
}

/// 文件夹行：path 是相对音乐根目录的路径，label 是显示名。
#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub path: String,
    pub label: String,
    pub count: usize,
    pub duration: f64,
    pub parent: bool,
}

pub fn parent_folder(path: &str) -> String {
    path.rsplit_once('/')
        .map(|(parent, _)| parent.to_string())
        .unwrap_or_default()
}

/// 当前目录是否包含这个相对目录（递归包含子目录）喵~
pub fn within_folder(rel: &str, folder: &str) -> bool {
    folder.is_empty() || rel == folder || rel.starts_with(&format!("{folder}/"))
}

/// 列出当前目录的直接子文件夹喵~ recursive 决定统计里要不要算上更深层的歌曲。
pub fn subfolders(
    tracks: &[Track],
    roots: &[PathBuf],
    current: &str,
    recursive: bool,
) -> Vec<Folder> {
    let mut map: BTreeMap<String, (usize, f64)> = BTreeMap::new();
    for track in tracks {
        let rel = relative_folder(&track.path, roots);
        if !within_folder(&rel, current) || rel == current {
            continue;
        }
        let rest = if current.is_empty() {
            rel.as_str()
        } else {
            rel.strip_prefix(&format!("{current}/")).unwrap_or("")
        };
        let Some(child) = rest.split('/').next().filter(|name| !name.is_empty()) else {
            continue;
        };
        let path = if current.is_empty() {
            child.to_string()
        } else {
            format!("{current}/{child}")
        };
        let entry = map.entry(path.clone()).or_insert((0, 0.0));
        // 关闭「子目录歌曲」时只统计直接放在这一层文件夹里的歌喵~
        if recursive || rel == path {
            entry.0 += 1;
            entry.1 += track.meta.duration;
        }
    }

    let mut out = Vec::new();
    if !current.is_empty() {
        let path = parent_folder(current);
        let (count, duration) = tracks
            .iter()
            .filter(|track| {
                let rel = relative_folder(&track.path, roots);
                if recursive {
                    within_folder(&rel, &path)
                } else {
                    rel == path
                }
            })
            .fold((0, 0.0), |(count, duration), track| {
                (count + 1, duration + track.meta.duration)
            });
        out.push(Folder {
            path,
            label: "返回上级".into(),
            count,
            duration,
            parent: true,
        });
    }
    out.extend(map.into_iter().map(|(path, (count, duration))| {
        let label = path.rsplit('/').next().unwrap_or(&path).to_string();
        Folder {
            path,
            label,
            count,
            duration,
            parent: false,
        }
    }));
    out
}

/// 从 MP4 / M4A 的 moov.mvhd 里读时长，lofty 偶尔会返回 0 喵~
fn mp4_duration(path: &Path) -> Option<f64> {
    let mut file = fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let mut offset = 0u64;
    while offset + 8 <= len {
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut header = [0u8; 8];
        file.read_exact(&mut header).ok()?;
        let size = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as u64;
        let kind = &header[4..8];
        let (box_size, header_len) = match size {
            0 => (len - offset, 8),
            1 => {
                let mut ext = [0u8; 8];
                file.read_exact(&mut ext).ok()?;
                (u64::from_be_bytes(ext), 16)
            }
            other => (other, 8),
        };
        if box_size < header_len || offset + box_size > len {
            break;
        }
        if kind == b"moov" {
            return moov_duration(&mut file, offset + header_len, offset + box_size);
        }
        offset += box_size;
    }
    None
}

fn moov_duration(file: &mut fs::File, start: u64, end: u64) -> Option<f64> {
    let size = usize::try_from(end.checked_sub(start)?).ok()?;
    if size == 0 || size > 32 * 1024 * 1024 {
        return None;
    }
    let mut buf = vec![0u8; size];
    file.seek(SeekFrom::Start(start)).ok()?;
    file.read_exact(&mut buf).ok()?;
    let mut pos = 0usize;
    while pos + 8 <= buf.len() {
        let box_size =
            u32::from_be_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]) as usize;
        let kind = &buf[pos + 4..pos + 8];
        if box_size < 8 || pos + box_size > buf.len() {
            break;
        }
        if kind == b"mvhd" {
            let version = buf[pos + 8];
            let (timescale_at, duration_at, duration_len) = if version == 1 {
                (pos + 28, pos + 32, 8)
            } else {
                (pos + 20, pos + 24, 4)
            };
            if timescale_at + 4 > buf.len() || duration_at + duration_len > buf.len() {
                return None;
            }
            let timescale = u32::from_be_bytes([
                buf[timescale_at],
                buf[timescale_at + 1],
                buf[timescale_at + 2],
                buf[timescale_at + 3],
            ]) as f64;
            let duration = if duration_len == 8 {
                let mut bytes = [0u8; 8];
                bytes.copy_from_slice(&buf[duration_at..duration_at + 8]);
                u64::from_be_bytes(bytes) as f64
            } else {
                u32::from_be_bytes([
                    buf[duration_at],
                    buf[duration_at + 1],
                    buf[duration_at + 2],
                    buf[duration_at + 3],
                ]) as f64
            };
            if timescale > 0.0 && duration > 0.0 {
                return Some(duration / timescale);
            }
            return None;
        }
        pos += box_size;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("neko-test-{name}-{}-{stamp}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn track(path: &str, artist: &str, album: &str, genre: &str, duration: f64) -> Track {
        let meta = Meta {
            title: path.to_string(),
            artist: artist.into(),
            album: album.into(),
            genre: genre.into(),
            duration,
            ..Meta::default()
        };
        Track {
            path: PathBuf::from(path),
            title: meta.title.clone(),
            modified: 0,
            meta,
        }
    }

    #[test]
    fn scans_nested_audio_and_ignores_other_files() {
        let dir = temp_dir("scan");
        fs::create_dir_all(dir.join("子目录")).unwrap();
        fs::write(dir.join("a.mp3"), b"x").unwrap();
        fs::write(dir.join("子目录/b.FLAC"), b"x").unwrap();
        fs::write(dir.join("cover.jpg"), b"x").unwrap();
        fs::write(dir.join(".hidden.mp3"), b"x").unwrap();
        let mut index = Index::default();
        let tracks = scan_dirs(std::slice::from_ref(&dir), &mut index);
        assert_eq!(tracks.len(), 2);
        let nested_track = tracks.iter().find(|t| t.title == "b").unwrap();
        assert_eq!(nested_track.meta.album, "子目录");
        let nested = scan_dirs(&[dir.clone(), dir.join("子目录")], &mut index);
        assert_eq!(nested.len(), 2, "重叠目录不应重复收录");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn writes_utf8_m3u() {
        let dir = temp_dir("m3u");
        let track = Track {
            path: dir.join("夜空中最亮的星.m4a"),
            title: "夜空中最亮的星".into(),
            modified: 0,
            meta: Meta {
                title: "夜空中最亮的星".into(),
                ..Meta::default()
            },
        };
        let list = dir.join("list.m3u");
        write_m3u(&list, &[track]).unwrap();
        let text = fs::read_to_string(&list).unwrap();
        assert!(text.starts_with("#EXTM3U\n"));
        assert!(text.contains("夜空中最亮的星.m4a"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn formats_durations() {
        assert_eq!(duration_text(83.2), "01:23");
        assert_eq!(duration_text(3723.0), "1:02:03");
        assert_eq!(duration_text(f64::NAN), "--:--");
        assert_eq!(human_duration(45.0), "45 秒");
        assert_eq!(human_duration(125.0), "2 分 5 秒");
        assert_eq!(human_duration(7325.0), "2 小时 2 分");
    }

    #[test]
    fn groups_tracks_by_relative_folder() {
        let roots = [PathBuf::from("/music")];
        let track = |path: &str| Track {
            path: PathBuf::from(path),
            title: String::new(),
            modified: 0,
            meta: Meta::default(),
        };
        let tracks = [
            track("/music/a.mp3"),
            track("/music/rock/b.mp3"),
            track("/music/rock/c.mp3"),
            track("/music/jazz/d.mp3"),
        ];
        let folders = folders(&tracks, &roots);
        assert_eq!(
            folders,
            vec![
                ("".to_string(), 1),
                ("jazz".to_string(), 1),
                ("rock".to_string(), 2)
            ]
        );
    }

    #[test]
    fn groups_albums_by_artist_and_album() {
        let tracks = [
            track("/a/1.mp3", "A", "同名专辑", "rock", 180.0),
            track("/a/2.mp3", "A", "同名专辑", "rock", 200.0),
            track("/b/3.mp3", "B", "同名专辑", "pop", 120.0),
            track("/b/4.mp3", "B", "另一张", "pop", 100.0),
        ];
        let albums = groups(&tracks, "album");
        assert_eq!(albums.len(), 3);
        assert_eq!(albums[0].label, "同名专辑 · A");
        assert_eq!(albums[0].count, 2);
        assert_eq!(albums[0].duration, 380.0);
        assert_eq!(groups(&tracks, "artist").len(), 2);
        assert_eq!(groups(&tracks, "genre").len(), 2);
    }

    #[test]
    fn similarity_prefers_same_artist_and_genre() {
        let current = track("/a/1.mp3", "A", "专辑", "rock", 180.0);
        let same = track("/a/2.mp3", "A", "专辑", "rock", 185.0);
        let other = track("/b/1.mp3", "B", "别的", "pop", 300.0);
        assert!(similarity(&current, &same) > similarity(&current, &other));
        assert_eq!(similarity(&current, &other), 0.0);
    }

    #[test]
    fn relative_folder_prefers_nested_root() {
        let roots = [PathBuf::from("/music"), PathBuf::from("/music/rock")];
        let path = PathBuf::from("/music/rock/album/a.mp3");
        assert_eq!(relative_folder(&path, &roots), "album");
    }
}
