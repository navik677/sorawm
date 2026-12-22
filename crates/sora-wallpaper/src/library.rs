//! The wallpaper folder and the cache of thumbnails.

use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::UNIX_EPOCH,
};

use image::{RgbImage, imageops::FilterType};

const THUMBNAIL: (u32, u32) = (480, 270);
const PICTURES: [&str; 4] = ["jpg", "jpeg", "png", "webp"];
const VIDEOS: [&str; 5] = ["mp4", "webm", "mkv", "mov", "gif"];

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|e| extensions.contains(&e.to_ascii_lowercase().as_str()))
}

/// Whether the wallpaper moves.
pub fn is_video(path: &Path) -> bool {
    has_extension(path, &VIDEOS)
}

/// All pictures and videos in the folder and below it, by name.
pub fn pictures(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    collect(dir, 0, &mut found);
    found.sort_by_cached_key(|path| path.to_string_lossy().to_lowercase());
    found
}

fn collect(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        let hidden = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if hidden {
            continue;
        }
        if path.is_dir() {
            // Links may form a loop.
            if depth < 4 {
                collect(&path, depth + 1, found);
            }
        } else if has_extension(&path, &PICTURES) || is_video(&path) {
            found.push(path);
        }
    }
}

/// Where a file derived from `path` is cached; changes with the picture.
pub fn cached(cache: &Path, path: &Path, extension: &str) -> Option<PathBuf> {
    let meta = fs::metadata(path).ok()?;
    let mut hasher = DefaultHasher::new();
    path.hash(&mut hasher);
    meta.len().hash(&mut hasher);
    let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    modified.as_nanos().hash(&mut hasher);
    Some(cache.join(format!("{:016x}.{extension}", hasher.finish())))
}

/// Another process may read or write the same cache entry right now.
pub fn save(picture: &RgbImage, path: &Path) -> image::ImageResult<()> {
    let extension = path.extension().unwrap_or_default().to_string_lossy();
    let temporary = path.with_extension(format!("{}.{extension}", std::process::id()));
    picture.save(&temporary)?;
    fs::rename(&temporary, path)?;
    Ok(())
}

/// The content decides about the format, not the file name.
pub fn open(path: &Path) -> image::ImageResult<RgbImage> {
    let picture = image::ImageReader::open(path)?
        .with_guessed_format()?
        .decode()?;
    Ok(picture.into_rgb8())
}

/// A picture out of a video, in full size. Needs ffmpeg.
pub fn still(cache: &Path, video: &Path) -> Option<PathBuf> {
    let still = cached(cache, video, "still.png")?;
    // Many videos begin black; some are shorter than a second.
    for start in ["1", "0"] {
        if still.exists() {
            break;
        }
        let temporary = still.with_extension(format!("{}.png", std::process::id()));
        // `file:` keeps names from being read as options or addresses.
        let mut input = std::ffi::OsString::from("file:");
        input.push(video);
        let made = Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-ss", start, "-i"])
            .arg(input)
            .args(["-frames:v", "1", "-update", "1"])
            .arg(&temporary)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        if made && temporary.exists() {
            fs::rename(&temporary, &still).ok()?;
        }
    }
    still.exists().then_some(still)
}

pub fn thumbnail(cache: &Path, path: &Path) -> Option<PathBuf> {
    let thumbnail = cached(cache, path, "jpg")?;
    if !thumbnail.exists() {
        let source = if is_video(path) {
            still(cache, path)?
        } else {
            path.to_path_buf()
        };
        let picture = image::DynamicImage::ImageRgb8(open(&source).ok()?);
        let small = picture.resize_to_fill(THUMBNAIL.0, THUMBNAIL.1, FilterType::Triangle);
        save(&small.into_rgb8(), &thumbnail).ok()?;
    }
    Some(thumbnail)
}

/// Calls `ready` for every readable picture in order, as soon as possible.
pub fn thumbnails(cache: &Path, pictures: &[PathBuf], mut ready: impl FnMut(&Path, &Path)) {
    let next = AtomicUsize::new(0);
    // Every thread holds a decoded picture; more would only cost memory.
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    let (sender, results) = mpsc::channel();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            let (next, sender) = (&next, sender.clone());
            scope.spawn(move || {
                while let Some((index, path)) = {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    pictures.get(index).map(|path| (index, path))
                } {
                    if sender.send((index, thumbnail(cache, path))).is_err() {
                        return;
                    }
                }
            });
        }
        drop(sender);
        let mut waiting = vec![None; pictures.len()];
        let mut shown = 0;
        for (index, thumbnail) in results {
            waiting[index] = Some(thumbnail);
            while let Some(Some(thumbnail)) = waiting.get(shown) {
                if let Some(thumbnail) = thumbnail {
                    ready(&pictures[shown], thumbnail);
                }
                shown += 1;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_a_still_picture_out_of_videos() {
        assert!(is_video(Path::new("a.MP4")) && is_video(Path::new("b.gif")));
        assert!(!is_video(Path::new("a.png")) && !is_video(Path::new("mp4")));
        if Command::new("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("sora-video-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        // Shorter than the second at which the picture is usually taken.
        let video = dir.join("- 100%: short.gif");
        let made = Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-f", "lavfi", "-i"])
            .arg("color=red:size=64x36:duration=0.4:rate=10")
            .arg(format!("file:{}", video.display()))
            .status();
        assert!(made.unwrap().success());
        assert_eq!(pictures(&dir), std::slice::from_ref(&video));
        let picture = open(&still(&dir, &video).unwrap()).unwrap();
        assert_eq!(picture.dimensions(), (64, 36));
        let [r, g, b] = picture.get_pixel(30, 20).0;
        assert!(r > 240 && g < 10 && b < 10);
        let small = thumbnail(&dir, &video).unwrap();
        assert_eq!(image::image_dimensions(small).unwrap(), THUMBNAIL);
        fs::write(dir.join("broken.mp4"), "no video").unwrap();
        assert!(thumbnail(&dir, &dir.join("broken.mp4")).is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn finds_pictures_and_makes_thumbnails_in_order() {
        let dir = std::env::temp_dir().join(format!("sora-library-{}", std::process::id()));
        let cache = dir.join(".cache");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::create_dir_all(&cache).unwrap();
        for name in ["b.PNG", "sub/c.jpg", "a.webp"] {
            RgbImage::new(64, 64)
                .save_with_format(dir.join(name), image::ImageFormat::Png)
                .unwrap();
        }
        fs::write(dir.join("broken.png"), "no picture").unwrap();
        fs::write(dir.join("notes.txt"), "").unwrap();

        let found = pictures(&dir);
        assert_eq!(found.len(), 4);
        let mut names = Vec::new();
        thumbnails(&cache, &found, |path, thumbnail| {
            assert_eq!(image::image_dimensions(thumbnail).unwrap(), THUMBNAIL);
            names.push(
                path.strip_prefix(&dir)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .to_string(),
            );
        });
        assert_eq!(names, ["a.webp", "b.PNG", "sub/c.jpg"]);
        assert!(pictures(&dir.join("missing")).is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }
}
