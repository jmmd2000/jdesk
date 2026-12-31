//! The files in a folder, for the list that opens when `@` is typed.

use std::collections::VecDeque;
use std::fs;
use std::path::Path;

use crate::error::HelperError;
use crate::git;

/// How many files one reply lists.
const MOST_FILES: usize = 5_000;
/// How many entries of a folder that is no repo are looked at.
const MOST_ENTRIES: usize = 50_000;
/// A folder that is no repo has no list of what to leave out, and this one can hold more files than all the rest.
const LEFT_OUT: &str = "node_modules";

#[derive(Debug, PartialEq, Eq)]
pub struct FolderFiles {
    /// Paths from the folder, in order.
    pub files: Vec<String>,
    /// True when there are more than are listed.
    pub more: bool,
}

/// Lists the files in the folder. In a git repo these are the ones that the repo has or does not ignore.
/// A link that leads out of the folder is left out.
pub async fn list(folder: &Path) -> Result<FolderFiles, HelperError> {
    let list = [
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
        "--deduplicate",
    ];
    let of_repo = git::run(folder, &list).await;
    let folder = folder.to_path_buf();
    tokio::task::spawn_blocking(move || {
        // Without a link in it, so that a file's real path can be compared with it.
        let folder = folder.canonicalize().unwrap_or(folder);
        match of_repo {
            Some(output) => files_of_repo(&folder, &output),
            None => files_of_folder(&folder, MOST_ENTRIES),
        }
    })
    .await
    .map_err(HelperError::Task)
}

/// `git` also lists a file that has been deleted and a repo inside the repo, so each path is looked at.
fn files_of_repo(folder: &Path, output: &[u8]) -> FolderFiles {
    let mut files = Vec::new();
    // A name that is not text can't be typed in a message.
    let paths = output
        .split(|byte| *byte == 0)
        .filter_map(|path| std::str::from_utf8(path).ok());
    for path in paths {
        if path.is_empty() || !is_file_inside(folder, &folder.join(path)) {
            continue;
        }
        if files.len() == MOST_FILES {
            return FolderFiles { files, more: true };
        }
        files.push(path.to_string());
    }
    files.sort();
    FolderFiles { files, more: false }
}

/// Walks the folder level by level, so that a list that is cut short has the nearest files.
fn files_of_folder(folder: &Path, most_entries: usize) -> FolderFiles {
    let mut files = Vec::new();
    let mut waiting = VecDeque::from([String::new()]);
    let mut entries = 0;
    let mut more = false;
    'folders: while let Some(prefix) = waiting.pop_front() {
        // A folder that can't be read is passed over.
        for entry in fs::read_dir(folder.join(&prefix))
            .into_iter()
            .flatten()
            .flatten()
        {
            entries += 1;
            if entries > most_entries || files.len() == MOST_FILES {
                more = true;
                break 'folders;
            }
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let path = format!("{prefix}{name}");
            // The type of the entry itself: a link to a folder is not a folder here.
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                if !name.starts_with('.') && name != LEFT_OUT {
                    waiting.push_back(format!("{path}/"));
                }
            } else if is_file_inside(folder, &entry.path()) {
                files.push(path);
            }
        }
    }
    files.sort();
    FolderFiles { files, more }
}

/// Whether the path leads to a file that is in the folder, also when it goes through a link.
/// `folder` is a real path.
fn is_file_inside(folder: &Path, path: &Path) -> bool {
    path.canonicalize()
        .is_ok_and(|real| real.starts_with(folder) && real.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_folder_gives_the_nearest_files_and_says_that_there_are_more() {
        let parent = tempfile::tempdir().unwrap();
        fs::create_dir_all(parent.path().join("a/deep")).unwrap();
        for name in ["b.txt", "c.txt", "a/deep/d.txt"] {
            fs::write(parent.path().join(name), "").unwrap();
        }
        let folder = parent.path().canonicalize().unwrap();
        let list = |most_entries| files_of_folder(&folder, most_entries);
        let all = ["a/deep/d.txt", "b.txt", "c.txt"]
            .map(str::to_string)
            .to_vec();
        assert_eq!(
            list(5),
            FolderFiles {
                files: all,
                more: false
            }
        );
        let near = ["b.txt", "c.txt"].map(str::to_string).to_vec();
        assert_eq!(
            list(4),
            FolderFiles {
                files: near,
                more: true
            }
        );
    }
}
