// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The endings by which the index, which knows no more than names, tells
//! the kinds of files apart.

const DOCUMENTS: &[&str] = &[
    "doc", "docx", "odt", "rtf", "txt", "md", "pdf", "xls", "xlsx", "ods", "csv", "ppt", "pptx",
    "odp", "epub",
];
const PICTURES: &[&str] = &[
    "png", "jpg", "jpeg", "jfif", "gif", "bmp", "webp", "tif", "tiff", "heic", "heif", "avif",
    "svg", "ico",
];
const VIDEOS: &[&str] = &[
    "mp4", "mkv", "mov", "avi", "webm", "wmv", "m4v", "mpg", "mpeg",
];
const MUSIC: &[&str] = &["mp3", "flac", "wav", "ogg", "opus", "m4a", "aac", "wma"];

/// The endings of the files of `kind`, a word of `System.Kind` of Windows
/// Search; `None` where no ending tells the kind, as of a game.
pub fn endings_of(kind: &str) -> Option<&'static [&'static str]> {
    Some(match kind {
        "document" => DOCUMENTS,
        "picture" => PICTURES,
        "video" => VIDEOS,
        "music" => MUSIC,
        "program" => &["exe", "msi", "bat", "cmd", "com", "ps1"],
        "link" => &["lnk", "url"],
        "email" => &["eml", "msg"],
        "contact" => &["vcf"],
        "calendar" => &["ics"],
        "note" => &["one"],
        "playlist" => &["m3u", "m3u8", "pls", "wpl"],
        // No ending, as it is the kind of what has none.
        "folder" => &[],
        _ => return None,
    })
}
