//! Shared rendering context (asset links for markdown/HTML output).

use std::collections::HashMap;
use std::path::Path;

use crate::assets::{relative_output_path, WrittenAsset};
use crate::paths::{portable_path_display, MailOutputPaths};

/// Lookup table for resolving `cid:` and filenames to relative asset paths in markdown.
#[derive(Debug, Clone, Default)]
pub struct ImageRefMap {
    refs: HashMap<String, String>,
}

impl ImageRefMap {
    #[cfg(test)]
    pub fn from_pairs(pairs: &[(&str, &str)]) -> Self {
        let refs = pairs
            .iter()
            .map(|(key, href)| (key.to_string(), href.to_string()))
            .collect();
        Self { refs }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        let normalized = normalize_cid_key(key);
        self.refs
            .get(&normalized)
            .or_else(|| self.refs.get(&key.to_ascii_lowercase()))
            .map(String::as_str)
    }

    pub fn is_empty(&self) -> bool {
        self.refs.is_empty()
    }
}

/// Builds relative markdown links for extracted assets next to a `.md` output file.
pub fn build_image_ref_map(
    md_path: &Path,
    paths: &MailOutputPaths,
    written: &[WrittenAsset],
) -> ImageRefMap {
    let mut refs = HashMap::new();
    let assets_dir = paths.assets_dir();
    for asset in written {
        let href = relative_asset_href(md_path, &assets_dir.join(&asset.filename));
        if let Some(cid) = &asset.content_id {
            insert_cid_aliases(&mut refs, cid, &href);
        }
        refs.insert(asset.filename.to_ascii_lowercase(), href.clone());
    }
    ImageRefMap { refs }
}

fn relative_asset_href(md_path: &Path, asset_file: &Path) -> String {
    let md_dir = md_path.parent().unwrap_or_else(|| Path::new("."));
    asset_file
        .strip_prefix(md_dir)
        .map(portable_path_display)
        .unwrap_or_else(|_| {
            asset_file
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| relative_output_path(md_dir, asset_file))
        })
}

fn insert_cid_aliases(map: &mut HashMap<String, String>, cid: &str, href: &str) {
    let norm = normalize_cid_key(cid);
    map.insert(norm.clone(), href.to_string());
    if let Some(at) = norm.find('@') {
        map.insert(norm[..at].to_string(), href.to_string());
    }
}

fn normalize_cid_key(cid: &str) -> String {
    cid.trim()
        .trim_matches(|c| c == '<' || c == '>')
        .trim_start_matches("cid:")
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::MailOutputPaths;
    use std::path::PathBuf;

    #[test]
    fn relative_href_from_md_to_assets_dir() {
        let out = PathBuf::from("/out");
        let md = out.join("mail.md");
        let paths = MailOutputPaths::new(&out, &out, &PathBuf::from("/in/mail.eml"));
        let map = build_image_ref_map(
            &md,
            &paths,
            &[WrittenAsset {
                filename: "logo.png".into(),
                relative_path: "logo.png".into(),
                mime_type: Some("image/png".into()),
                content_id: Some("logo@cid".into()),
                inline: true,
                size: 10,
            }],
        );
        assert_eq!(map.get("logo@cid"), Some("mail.assets/logo.png"));
    }
}
