//! Paired-install read-only secondary wasteland BSA fallback mounting and `crossgame\`
//! addressing (`docs/design/paired-installs.md`) [design].
//!
//! Secondary archives always mount below every primary archive and loose file so they
//! never shadow active-wasteland assets.

use super::*;

/// Virtual prefix for explicitly addressing secondary-wasteland assets mounted in
/// Paired-install mode (`crossgame\meshes\...`, `crossgame\textures\...`),
/// resolving directly against the linked wasteland's read-only archives even when the
/// active wasteland ships a different file at the same relative path [design].
pub const CROSS_GAME_PREFIX: &str = "crossgame\\";

impl Vfs {
    /// Mount the secondary wasteland's read-only BSA archives at **strictly lowest
    /// precedence** for paired-install cross-game carried items [design]:
    ///
    /// - Any path already present in the active wasteland's archives or loose files is
    ///   never overwritten.
    /// - Non-colliding paths from the secondary wasteland resolve transparently through
    ///   normal [`Vfs::read`] / [`Vfs::exists`] calls (so cross-game NIFs and their
    ///   textures render natively).
    /// - Every named secondary entry is also indexed under [`CROSS_GAME_PREFIX`]
    ///   (`crossgame\<path>`), allowing cross-game items whose top-level model or icon
    ///   path exists in both games to address the secondary BSA explicitly.
    ///
    /// Returns the number of secondary archives mounted.
    pub fn mount_fallback_archives<S: AsRef<str>>(
        &mut self,
        secondary_data: &Path,
        secondary_plugins: &[S],
    ) -> usize {
        let base_list = {
            let is_fo3 = secondary_plugins
                .first()
                .is_some_and(|p| p.as_ref().eq_ignore_ascii_case("Fallout3.esm"));
            if is_fo3 {
                FO3_DEFAULT_ARCHIVE_LIST.as_slice()
            } else {
                DEFAULT_ARCHIVE_LIST.as_slice()
            }
        };
        let plugins: Vec<&str> = secondary_plugins.iter().map(AsRef::as_ref).collect();
        let order = Vfs::archive_order_in(secondary_data, None, base_list, &plugins);
        let files: Vec<(String, PathBuf)> = order
            .into_iter()
            .map(|n| {
                let p = secondary_data.join(&n);
                (n, p)
            })
            .collect();
        self.mount_fallback_archive_files(&files)
    }

    /// Mount explicit `(display_name, path)` secondary archives at strictly lowest
    /// precedence (highest-precedence secondary archive last in `archives`, matching
    /// [`Vfs::open_files`]).
    pub fn mount_fallback_archive_files(&mut self, archives: &[(String, PathBuf)]) -> usize {
        let mut mounted = 0usize;
        // Iterate highest-precedence secondary archive first so `or_insert` preserves
        // DLC > Update > Base ordering within the secondary wasteland while NEVER
        // overwriting any primary wasteland archive or loose file.
        for (name, file) in archives.iter().rev() {
            let mut a = match Archive::open(file) {
                Ok(a) => a,
                Err(e) => {
                    tracing::warn!(archive = %name, path = %file.display(), error = %e, "secondary fallback archive skipped");
                    self.skipped
                        .push((format!("crossgame:{name}"), e.to_string()));
                    continue;
                }
            };
            let ai = self.archives.len();
            let named = a.names_present();
            for &(folder, file_idx) in &a.hash_only {
                let f = &a.folders[folder];
                self.by_hash
                    .entry((f.hash, f.files[file_idx].hash))
                    .or_insert(Location::Archive {
                        archive: ai,
                        folder,
                        file: file_idx,
                    });
            }
            let mut prefix = String::new();
            for (folder_index, folder) in a.folders.iter().enumerate() {
                if !named {
                    break;
                }
                prefix.clear();
                push_normalized(&mut prefix, &folder.decoded_name());
                for (file_index, record) in folder.files.iter().enumerate() {
                    let rec_name = record.decoded_name();
                    let mut key = String::with_capacity(prefix.len() + 1 + rec_name.len());
                    key.push_str(&prefix);
                    if !folder.name.is_empty() {
                        push_normalized(&mut key, "\\");
                    }
                    push_normalized(&mut key, &rec_name);
                    let loc = Location::Archive {
                        archive: ai,
                        folder: folder_index,
                        file: file_index,
                    };
                    let mut prefixed = String::with_capacity(CROSS_GAME_PREFIX.len() + key.len());
                    prefixed.push_str(CROSS_GAME_PREFIX);
                    prefixed.push_str(&key);
                    self.index.entry(prefixed).or_insert(loc);
                    self.index.entry(key).or_insert(loc);
                }
            }
            self.archives.push(MountedArchive {
                name: format!("crossgame:{name}"),
                path: file.clone(),
                file: a.file(),
                header: a.header.clone(),
                file_len: a.file_len(),
                folders: std::mem::take(&mut a.folders),
                #[cfg(not(any(windows, unix)))]
                reader: Mutex::new(a),
            });
            mounted += 1;
        }
        mounted
    }

    /// Number of paired-install secondary fallback archives currently mounted.
    pub fn fallback_archive_count(&self) -> usize {
        self.archives
            .len()
            .saturating_sub(self.primary_archive_count)
    }

    /// Whether `path` exists in the primary wasteland (loose files or primary BSAs),
    /// ignoring lowest-precedence secondary fallback archives.
    pub fn exists_in_primary(&self, path: &str) -> bool {
        let key = normalize_cow(path);
        match self.locate(&key) {
            Some(Location::Loose) => true,
            Some(Location::Archive { archive, .. }) => archive < self.primary_archive_count,
            None => false,
        }
    }

    // Primaries are indexed low to high. Fallbacks are appended high to low.
    pub(super) fn archive_precedes(&self, candidate: usize, current: usize) -> bool {
        match (
            candidate < self.primary_archive_count,
            current < self.primary_archive_count,
        ) {
            (true, true) => candidate > current,
            (false, false) => candidate < current,
            (primary, _) => primary,
        }
    }

    pub(super) fn lookup_key<'a>(&self, key: &'a str) -> std::borrow::Cow<'a, str> {
        if self.fallback_archive_count() == 0 {
            return std::borrow::Cow::Borrowed(key);
        }
        Self::rewrite_crossgame_key(key)
    }

    /// Rewrite `meshes\crossgame\<rest>` and `textures\crossgame\<rest>` keys to their
    /// canonical `crossgame\...` index form, avoiding duplicate `meshes\` / `textures\`
    /// prefixes if callers already included one [design].
    pub(crate) fn rewrite_crossgame_key<'a>(key: &'a str) -> std::borrow::Cow<'a, str> {
        use std::borrow::Cow;
        if let Some(rest) = key.strip_prefix("meshes\\crossgame\\") {
            if rest.starts_with("meshes\\") {
                Cow::Owned(format!("{CROSS_GAME_PREFIX}{rest}"))
            } else {
                Cow::Owned(format!("{CROSS_GAME_PREFIX}meshes\\{rest}"))
            }
        } else if let Some(rest) = key.strip_prefix("textures\\crossgame\\") {
            if rest.starts_with("textures\\") {
                Cow::Owned(format!("{CROSS_GAME_PREFIX}{rest}"))
            } else {
                Cow::Owned(format!("{CROSS_GAME_PREFIX}textures\\{rest}"))
            }
        } else {
            Cow::Borrowed(key)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use fnv_bsa::{encode_block, flags, write_archive, WriteFile, WriteFolder};

    fn archive(path: &Path, folder: &[u8], payload: &[u8], names: bool, compressed: bool) {
        let mut opts = if names {
            flags::DIR_NAMES | flags::FILE_NAMES
        } else {
            0
        };
        if compressed {
            opts |= flags::COMPRESSED_DEFAULT;
        }
        let file = WriteFile {
            name: b"sample.nif".to_vec(),
            size_flag_bits: 0,
            data: encode_block(payload, compressed, None),
        };
        let mut bytes = Vec::new();
        write_archive(
            &mut bytes,
            opts,
            1,
            0,
            &[WriteFolder {
                name: folder.to_vec(),
                files: vec![file],
            }],
        )
        .unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn fixture(label: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("synthetic-vfs-{label}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn assert_primary(vfs: &Vfs, path: &str) {
        assert!(matches!(
            vfs.locate(path),
            Some(Location::Archive { archive: 0, .. })
        ));
        assert!(matches!(
            vfs.locate_archived(path),
            Some(Location::Archive { archive: 0, .. })
        ));
        assert_eq!(vfs.source_kind(path), Some(SourceKind::Stored));
        assert_eq!(
            vfs.read_range(path, 1, 3).unwrap().unwrap(),
            (b"rim".to_vec(), SourceKind::Stored)
        );
        assert_eq!(vfs.read(path).unwrap().unwrap(), b"primary");
    }

    #[test]
    fn unnamed_secondary_supports_unprefixed_hash_lookup_only() {
        let dir = fixture("secondary-hash");
        let mut vfs = Vfs::open(&dir, &[]).unwrap();
        let key = r"meshes\sample.nif";
        archive(&dir.join("two.bsa"), b"meshes", b"secondary", false, false);
        assert_eq!(vfs.mount_fallback_archive_files(&[("two.bsa".into(), dir.join("two.bsa"))]), 1);
        assert!(!vfs.index.contains_key(key));
        assert_eq!(vfs.source_kind(key), Some(SourceKind::Stored));
        assert_eq!(vfs.read_range(key, 1, 3).unwrap().unwrap().0, b"eco");
        assert!(vfs.source_kind(r"meshes\crossgame\sample.nif").is_none());
        drop(vfs);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn primary_hash_beats_secondary_name() {
        let dir = fixture("hashed");
        let key = r"meshes\sample.nif";
        archive(&dir.join("one.bsa"), b"meshes", b"primary", false, false);
        let mut vfs = Vfs::open(&dir, &["one.bsa".into()]).unwrap();
        assert!(!vfs.index.contains_key(key));
        assert_primary(&vfs, key);
        archive(&dir.join("two.bsa"), b"meshes", b"secondary", true, true);
        assert_eq!(
            vfs.mount_fallback_archive_files(&[("two.bsa".into(), dir.join("two.bsa"))]),
            1
        );
        assert!(vfs.index.contains_key(key));
        assert_primary(&vfs, key);
        assert!(vfs.exists_in_primary(key));
        assert_eq!(
            vfs.read(r"meshes\crossgame\sample.nif").unwrap().unwrap(),
            b"secondary"
        );
        drop(vfs);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn single_game_crossgame_is_a_literal_directory() {
        let dir = fixture("literal");
        archive(
            &dir.join("one.bsa"),
            br"meshes\crossgame",
            b"primary",
            true,
            false,
        );
        let vfs = Vfs::open(&dir, &["one.bsa".into()]).unwrap();
        assert_eq!(vfs.fallback_archive_count(), 0);
        assert_primary(&vfs, r"meshes\crossgame\sample.nif");
        drop(vfs);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
