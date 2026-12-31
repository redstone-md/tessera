// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The versions releases are named by, and which of them is newer than the
//! one running.

use std::cmp::Ordering;

/// What comes before the name of a release in the list of releases.
pub const TAG_MARK: &str = "/releases/tag/";

/// One part of what follows the hyphen of a version.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    /// Numbers come before words.
    Number(u64),
    Word(String),
}

/// A version as releases are named: three numbers, and for a preview a
/// hyphen and parts between dots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    numbers: [u64; 3],
    preview: Vec<Part>,
}

impl Version {
    /// Reads `name`, with or without a `v` before it; what follows a `+`
    /// does not count.
    pub fn parse(name: &str) -> Option<Self> {
        let name = name.strip_prefix('v').unwrap_or(name);
        let plain = |letter: char| letter.is_ascii_alphanumeric() || ".-+".contains(letter);
        if !name.chars().all(plain) {
            return None;
        }
        let name = name.split('+').next()?;
        let (numbers, preview) = match name.split_once('-') {
            Some((numbers, preview)) => (numbers, Some(preview)),
            None => (name, None),
        };
        let mut read = numbers.split('.').map(str::parse::<u64>);
        let numbers = [read.next()?.ok()?, read.next()?.ok()?, read.next()?.ok()?];
        if read.next().is_some() {
            return None;
        }
        let part = |part: &str| match part.parse() {
            Ok(number) => Part::Number(number),
            Err(_) => Part::Word(part.to_owned()),
        };
        let preview: Vec<Part> = preview
            .map(|preview| preview.split('.').map(part).collect())
            .unwrap_or_default();
        Some(Self { numbers, preview })
    }

    fn is_preview(&self) -> bool {
        !self.preview.is_empty()
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let numbers = self.numbers.cmp(&other.numbers);
        // A preview comes before the release it leads to.
        numbers.then_with(|| match (self.is_preview(), other.is_preview()) {
            (false, false) => Ordering::Equal,
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (true, true) => self.preview.cmp(&other.preview),
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The name of the newest release in `feed`, the list of releases as
/// GitHub gives it, that is newer than `running`; previews count only
/// with `previews`. Names that are no versions are passed over.
pub fn newer_release(feed: &str, running: &Version, previews: bool) -> Option<String> {
    let names = feed.split(TAG_MARK).skip(1).filter_map(|rest| {
        let name = rest.split(['"', '<', '?', '#', '&', '/']).next()?;
        let version = Version::parse(name)?;
        (previews || !version.is_preview()).then_some((version, name))
    });
    let (version, name) = names.max_by(|one, other| one.0.cmp(&other.0))?;
    (version > *running).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(name: &str) -> Version {
        Version::parse(name).unwrap()
    }

    #[test]
    fn versions_are_read_and_ordered() {
        assert_eq!(version("v1.2.3").numbers, [1, 2, 3]);
        assert_eq!(version("1.2.3+build"), version("v1.2.3"));
        assert!(Version::parse("1.2").is_none());
        assert!(Version::parse("1.2.3.4").is_none());
        assert!(Version::parse("nightly").is_none());
        assert!(Version::parse("1.2.3-rc 1").is_none());
        assert!(version("0.2.0") > version("0.2.0-dev"));
        assert!(version("0.2.0-dev") > version("0.1.0-alpha.22"));
        assert!(version("0.1.0-alpha.22") > version("0.1.0-alpha.9"));
        assert!(version("0.1.0-beta") > version("0.1.0-alpha.22"));
        assert!(version("0.1.0-alpha.1") > version("0.1.0-alpha"));
        assert!(version("0.10.0") > version("0.9.9"));
    }

    #[test]
    fn the_running_version_is_one() {
        assert!(Version::parse(env!("CARGO_PKG_VERSION")).is_some());
    }

    #[test]
    fn the_newest_release_is_told_only_when_it_is_newer() {
        let feed = r#"<feed>
            <entry><link href="https://github.com/a/b/releases/tag/v0.3.0-rc.1"/></entry>
            <entry><link href="https://github.com/a/b/releases/tag/v0.2.1"/></entry>
            <entry><link href="https://github.com/a/b/releases/tag/nightly"/></entry>
            <content>&lt;a href=&quot;/a/b/releases/tag/v0.2.1-rc.2&quot;&gt;v9.9.9&lt;/a&gt;</content>
            <entry><link href="https://github.com/a/b/releases/tag/v0.2.0"/></entry>
        </feed>"#;
        let found = |running: &str, previews| newer_release(feed, &version(running), previews);
        assert_eq!(found("0.2.0", false).as_deref(), Some("v0.2.1"));
        assert_eq!(found("0.2.0", true).as_deref(), Some("v0.3.0-rc.1"));
        assert_eq!(found("0.2.1", false), None);
        assert_eq!(found("0.3.0", true), None);
        assert_eq!(
            newer_release("<feed></feed>", &version("0.1.0"), true),
            None
        );
    }
}
