//! Native TTW read-only secondary wasteland BSA fallback mounting and `crossgame\`
//! addressing (`docs/design/native-ttw.md`) [design].
//!
//! Secondary archives always mount below every primary archive and loose file so they
//! never shadow active-wasteland assets.

use super::*;

/// Virtual prefix for explicitly addressing secondary-wasteland assets mounted in
/// Native TTW dual-wasteland mode (`crossgame\meshes\...`, `crossgame\textures\...`),
/// resolving directly against the linked wasteland's read-only archives even when the
/// active wasteland ships a different file at the same relative path [design].
pub const CROSS_GAME_PREFIX: &str = "crossgame\\";

impl Vfs {
    /// Mount the secondary wasteland's read-only BSA archives at **strictly lowest
    /// precedence** for Native TTW cross-game carried items [design]:
    ///
    /// - Any path already present in the active wasteland's archives or loose files is
    ///   never overwritten (0% host-wasteland collisions).
    /// - Non-colliding paths from the secondary wasteland resolve transparently through
    ///   normal [`Vfs::read`] / [`Vfs::exists`] calls (so cross-game NIFs and their
    ///   textures render natively).
    /// - Every secondary entry is also indexed under [`CROSS_GAME_PREFIX`]
    ///   (`crossgame\<path>`), allowing cross-game items whose top-level model or icon
    ///   path exists in both games to address the secondary BSA explicitly.
    ///
    /// Returns the number of secondary archives mounted.
    pub fn mount_fallback_archives<S: AsRef<str>>(&mut self, secondary_data: &Path, secondary_plugins: &[S]) -> usize {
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
                    self.skipped.push((format!("crossgame:{name}"), e.to_string()));
                    continue;
                }
            };
            let ai = self.archives.len();
            let named = a.names_present();
            for &(folder, file_idx) in &a.hash_only {
                let f = &a.folders[folder];
                self.by_hash
                    .entry((f.hash, f.files[file_idx].hash))
                    .or_insert(Location::Archive { archive: ai, folder, file: file_idx });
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
                    let loc = Location::Archive { archive: ai, folder: folder_index, file: file_index };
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

    /// Number of Native TTW secondary fallback archives currently mounted.
    pub fn fallback_archive_count(&self) -> usize {
        self.archives.len().saturating_sub(self.primary_archive_count)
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

    #[test]
    fn fallback_secondary_archives_never_shadow_primary_and_support_crossgame_prefix() {
        use fnv_bsa::{encode_block, flags, write_archive, WriteFile, WriteFolder};
        let dir = std::env::temp_dir().join(format!("nvf-vfs-fallback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let primary_dir = dir.join("primary");
        let secondary_dir = dir.join("secondary");
        std::fs::create_dir_all(&primary_dir).unwrap();
        std::fs::create_dir_all(&secondary_dir).unwrap();

        type BsaFile<'a> = (&'a [u8], &'a [u8]);
        type BsaFolder<'a> = (&'a [u8], &'a [BsaFile<'a>]);
        let make_bsa = |path: &Path, folders: &[BsaFolder<'_>]| {
            let wf: Vec<WriteFolder> = folders
                .iter()
                .map(|(dir_name, files)| WriteFolder {
                    name: dir_name.to_vec(),
                    files: files
                        .iter()
                        .map(|(name, payload)| WriteFile {
                            name: name.to_vec(),
                            size_flag_bits: 0,
                            data: encode_block(payload, false, None),
                        })
                        .collect(),
                })
                .collect();
            let mut bytes = Vec::new();
            write_archive(&mut bytes, flags::DIR_NAMES | flags::FILE_NAMES, 0x1, 0, &wf).unwrap();
            std::fs::write(path, &bytes).unwrap();
        };

        make_bsa(
            &primary_dir.join("Primary.bsa"),
            &[(b"meshes\\weapons", &[(b"shared.nif", b"FNV_SHARED"), (b"fnv_only.nif", b"FNV_ONLY")])],
        );
        make_bsa(
            &secondary_dir.join("Fallout - Meshes.bsa"),
            &[(b"meshes\\weapons", &[(b"shared.nif", b"FO3_BASE_SHARED"), (b"chinese_ar.nif", b"FO3_CAR_BASE")])],
        );
        make_bsa(
            &secondary_dir.join("BrokenSteel - Main.bsa"),
            &[(b"meshes\\weapons", &[(b"chinese_ar.nif", b"FO3_CAR_DLC"), (b"dlc_only.nif", b"FO3_DLC")])],
        );

        let mut vfs = Vfs::open(&primary_dir, &["Primary.bsa".to_string()]).unwrap();
        let mounted = vfs.mount_fallback_archives(&secondary_dir, &["Fallout3.esm", "BrokenSteel.esm"]);
        assert_eq!(mounted, 2);
        assert_eq!(vfs.fallback_archive_count(), 2);

        // Primary always wins colliding paths.
        assert_eq!(vfs.read("meshes\\weapons\\shared.nif").unwrap().unwrap(), b"FNV_SHARED");
        assert_eq!(vfs.read("meshes\\weapons\\fnv_only.nif").unwrap().unwrap(), b"FNV_ONLY");

        // Non-colliding secondary paths resolve with DLC > Base precedence.
        assert_eq!(vfs.read("meshes\\weapons\\chinese_ar.nif").unwrap().unwrap(), b"FO3_CAR_DLC");
        assert_eq!(vfs.read("meshes\\weapons\\dlc_only.nif").unwrap().unwrap(), b"FO3_DLC");

        // Primary vs secondary presence checks.
        assert!(vfs.exists_in_primary("meshes\\weapons\\shared.nif"));
        assert!(!vfs.exists_in_primary("meshes\\weapons\\chinese_ar.nif"));

        // Explicit `crossgame\` prefix addresses secondary assets even on colliding paths,
        // including when callers prepend `meshes\` around a relative or already-prefixed path.
        assert_eq!(vfs.read("crossgame\\meshes\\weapons\\shared.nif").unwrap().unwrap(), b"FO3_BASE_SHARED");
        assert_eq!(vfs.read("meshes\\crossgame\\weapons\\shared.nif").unwrap().unwrap(), b"FO3_BASE_SHARED");
        assert_eq!(vfs.read("meshes\\crossgame\\meshes\\weapons\\shared.nif").unwrap().unwrap(), b"FO3_BASE_SHARED");
        assert_eq!(vfs.read("crossgame\\meshes\\weapons\\chinese_ar.nif").unwrap().unwrap(), b"FO3_CAR_DLC");

        drop(vfs);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
