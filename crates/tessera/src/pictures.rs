// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Pictures of the user's files that a view draws: each is read and made
//! ready aside, and the view is drawn again once it is there.

use std::collections::HashMap;
use std::fs;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use gpui::{AsyncApp, Context, WeakEntity};
use image::{DynamicImage, ImageDecoder, ImageReader};

use crate::files::drop_pictures;
use crate::icons::Icon;

/// The endings of the files that can be read.
const KINDS: [&str; 9] = [
    "jpg", "jpeg", "jfif", "png", "webp", "bmp", "gif", "tif", "tiff",
];

/// The most files that are listed of one folder.
const MOST_LISTED: usize = 2000;

/// Whether the name of the file at `path` is one of a picture.
pub fn is_picture(path: &Path) -> bool {
    let extension = path.extension().and_then(|extension| extension.to_str());
    extension.is_some_and(|extension| {
        KINDS
            .iter()
            .any(|kind| extension.eq_ignore_ascii_case(kind))
    })
}

/// The pictures right inside `folder`, the newest first.
pub fn pictures_of(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<_> = { entries.flatten() }
        .map(|entry| {
            (
                entry.metadata().and_then(|data| data.modified()).ok(),
                entry.path(),
            )
        })
        .filter(|(_, path)| is_picture(path))
        .take(MOST_LISTED)
        .collect();
    found.sort_by(|(one, _), (other, _)| other.cmp(one));
    found.into_iter().map(|(_, path)| path).collect()
}

/// Reads the picture at `path` the way up it was taken.
fn read(path: &Path) -> anyhow::Result<DynamicImage> {
    let failed = || format!("{} cannot be read", path.display());
    let file = BufReader::new(fs::File::open(path).with_context(failed)?);
    let reader = ImageReader::new(file).with_guessed_format()?;
    let mut decoder = reader.into_decoder().with_context(failed)?;
    let turned = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder).with_context(failed)?;
    image.apply_orientation(turned);
    Ok(image)
}

/// The pictures one view draws.
pub struct Pictures {
    /// Makes a picture ready to draw.
    made: fn(&Path, DynamicImage) -> Icon,
    /// By file; nothing while it is read and where it cannot be.
    kept: HashMap<PathBuf, Icon>,
}

impl Pictures {
    pub fn new(made: fn(&Path, DynamicImage) -> Icon) -> Self {
        Self {
            made,
            kept: HashMap::new(),
        }
    }

    /// The picture at `path`, which is asked for the first time. `of`
    /// finds these pictures in the view that draws them.
    pub fn picture<V: 'static>(
        &mut self,
        path: &Path,
        of: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) -> Icon {
        if let Some(kept) = self.kept.get(path) {
            return kept.clone();
        }
        self.kept.insert(path.to_owned(), None);
        let (made, path) = (self.made, path.to_owned());
        let reading = cx.background_executor().spawn({
            let path = path.clone();
            async move { Ok::<_, anyhow::Error>(made(&path, read(&path)?)) }
        });
        cx.spawn(async move |view: WeakEntity<V>, cx: &mut AsyncApp| {
            let picture = match reading.await {
                Ok(picture) => picture,
                Err(error) => {
                    report!("{error:#}");
                    return;
                }
            };
            view.update(cx, |view, cx| {
                // Another picture may be shown by now.
                if let Some(kept) = of(view).kept.get_mut(&path) {
                    *kept = picture;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        None
    }

    /// Lets go of every picture but those at `paths`.
    pub fn keep<V: 'static>(&mut self, paths: &[PathBuf], cx: &mut Context<V>) {
        let gone = self.kept.extract_if(|path, _| !paths.contains(path));
        let gone = gone.filter_map(|(_, picture)| picture).collect();
        drop_pictures(gone, cx);
    }
}
