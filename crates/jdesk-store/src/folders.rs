use std::fs;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::StoreError;

pub(crate) const DATABASE: &str = "jdesk.sqlite";
/// Has a folder for each session that belongs to no chat.
const EMPTY: &str = "empty";

/// Which kind of data a folder holds. The folder's name decides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    /// The copy used every day. Its folder is named `jdesk`.
    Daily,
    /// The development copy. Its folder's name ends in `_dev`.
    Dev,
    /// Test data. Its folder's name ends in `_test`.
    Test,
    /// End-to-end test data. Its folder's name ends in `_test_e2e`.
    TestE2E,
}

impl Tier {
    /// The tier of the folder at `path`, read from its name. `None` when the name names no tier.
    pub fn of_folder(path: &Path) -> Option<Tier> {
        Tier::from_folder_name(path.file_name()?.to_str()?)
    }

    fn from_folder_name(name: &str) -> Option<Tier> {
        if name == "jdesk" {
            return Some(Tier::Daily);
        }
        if name.ends_with("_test_e2e") {
            return Some(Tier::TestE2E);
        }
        if name.ends_with("_test") {
            return Some(Tier::Test);
        }
        if name.ends_with("_dev") {
            return Some(Tier::Dev);
        }
        None
    }
}

/// The folder that holds everything jdesk stores. Only its owner can read it.
#[derive(Debug, Clone)]
pub struct DataFolder {
    root: PathBuf,
    tier: Tier,
}

impl DataFolder {
    /// Opens the folder at `root`, creating it and its subfolders when they are missing.
    /// Fails when the folder's name names no tier.
    pub fn open(root: &Path) -> Result<DataFolder, StoreError> {
        let name = root
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let tier = Tier::from_folder_name(name)
            .ok_or_else(|| StoreError::UnknownTier(root.to_path_buf()))?;
        let folder = DataFolder {
            root: root.to_path_buf(),
            tier,
        };

        for path in [
            folder.root.clone(),
            folder.backups(),
            folder.logs(),
            folder.crashes(),
            folder.content(),
            folder.spool(),
            folder.traces(),
            folder.artefacts(),
        ] {
            create_private_folder(&path)?;
        }
        Ok(folder)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn tier(&self) -> Tier {
        self.tier
    }

    pub fn database_file(&self) -> PathBuf {
        self.root.join(DATABASE)
    }

    /// The index of the search. It can be made again from the database.
    pub fn search_file(&self) -> PathBuf {
        self.root.join("search.sqlite")
    }

    pub fn backups(&self) -> PathBuf {
        self.root.join("backups")
    }

    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn crashes(&self) -> PathBuf {
        self.root.join("crashes")
    }

    /// Large content, one file for each hash.
    pub fn content(&self) -> PathBuf {
        self.root.join("content")
    }

    /// Files that are not yet content: a long message still being written, and a content file half written.
    pub fn spool(&self) -> PathBuf {
        self.root.join("spool")
    }

    /// The raw lines of each chat, in a folder for each chat.
    pub fn traces(&self) -> PathBuf {
        self.root.join("trace")
    }

    /// The files that agents make for the user to look at, in a folder for each chat.
    pub fn artefacts(&self) -> PathBuf {
        self.root.join("artefacts")
    }

    /// Makes the artefacts folder of one chat, if there is none yet, and gives its path.
    pub fn open_chat_artefacts(&self, chat_id: &str) -> Result<PathBuf, StoreError> {
        let folder = self.artefacts().join(chat_id);
        create_private_folder(&folder)?;
        Ok(folder)
    }

    /// Makes a folder with nothing in it, for a session that belongs to no chat, and gives its path.
    pub fn open_empty_folder(&self, name: &str) -> Result<PathBuf, StoreError> {
        let parent = self.root.join(EMPTY);
        create_private_folder(&parent)?;
        let folder = parent.join(name);
        if folder.exists() {
            fs::remove_dir_all(&folder).map_err(StoreError::io("delete", &folder))?;
        }
        create_private_folder(&folder)?;
        Ok(folder)
    }

    /// Whether the path is inside the data folder of any copy of jdesk, wherever that one is. The path itself may be gone.
    pub fn holds(path: &Path) -> bool {
        path.ancestors().any(|ancestor| {
            Tier::of_folder(ancestor).is_some()
                && (ancestor.join(DATABASE).exists() || path.starts_with(ancestor.join(EMPTY)))
        })
    }

    /// Deletes the folder and everything in it. Refuses the daily folder.
    pub fn wipe(self) -> Result<(), StoreError> {
        if self.tier == Tier::Daily {
            return Err(StoreError::WipeRefused(self.root));
        }
        fs::remove_dir_all(&self.root).map_err(StoreError::io("delete", &self.root))
    }
}

pub(crate) fn create_private_folder(path: &Path) -> Result<(), StoreError> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .map_err(StoreError::io("create", path))?;
    // A folder that already existed keeps its old mode, so set it again.
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .map_err(StoreError::io("set the mode of", path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_tier_from_the_folder_name() {
        assert_eq!(Tier::from_folder_name("jdesk"), Some(Tier::Daily));
        assert_eq!(Tier::from_folder_name("jdesk_dev"), Some(Tier::Dev));
        assert_eq!(Tier::from_folder_name("jdesk_test"), Some(Tier::Test));
        assert_eq!(
            Tier::from_folder_name("jdesk_test_e2e"),
            Some(Tier::TestE2E)
        );
        assert_eq!(Tier::from_folder_name("jdesk_backup"), None);
        assert_eq!(Tier::from_folder_name("my_jdesk"), None);
    }

    #[test]
    fn refuses_a_folder_with_no_tier() {
        let parent = tempfile::tempdir().unwrap();
        let result = DataFolder::open(&parent.path().join("notes"));
        assert!(matches!(result, Err(StoreError::UnknownTier(_))));
    }

    #[test]
    fn creates_folders_only_the_owner_can_read() {
        let parent = tempfile::tempdir().unwrap();
        let folder = DataFolder::open(&parent.path().join("jdesk_test")).unwrap();
        let mode = fs::metadata(folder.backups()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn wipes_a_test_folder() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("jdesk_test");
        DataFolder::open(&root).unwrap().wipe().unwrap();
        assert!(!root.exists());
    }

    #[test]
    fn refuses_to_wipe_the_daily_folder() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("jdesk");
        let result = DataFolder::open(&root).unwrap().wipe();
        assert!(matches!(result, Err(StoreError::WipeRefused(_))));
        assert!(root.exists());
    }
}
