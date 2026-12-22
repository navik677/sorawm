//! The wallpaper folder and the cache of thumbnails.

use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::UNIX_EPOCH,
};

use image::{RgbImage, imageops::FilterType};

const THUMBNAIL: (u32, u32) = (480, 270);
const EXTENSIONS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

/// All pictures in the folder and below it, by name.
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
        } else if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        {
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

pub fn thumbnail(cache: &Path, path: &Path) -> Option<PathBuf> {
    let thumbnail = cached(cache, path, "jpg")?;
    if !thumbnail.exists() {
        let picture = image::DynamicImage::ImageRgb8(open(path).ok()?);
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
