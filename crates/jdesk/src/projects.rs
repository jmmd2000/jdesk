//! Finds the git repo that a folder is in.

use std::path::{Path, PathBuf};

use jdesk_core::project::{last_part, normal_remote};
use jdesk_store::Repo;

use crate::git;

/// The repo of the folder. `None` for a folder outside any repo. A second working copy that `git worktree` made
/// belongs to the repo it was made from.
pub async fn repo_of(folder: &Path) -> Option<Repo> {
    let common = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    let git_folder = PathBuf::from(git::line(folder, &common).await?);
    let path = if git_folder.ends_with(".git") {
        git_folder.parent()?.display().to_string()
    } else {
        // A repo inside another one keeps its data there.
        git::line(folder, &["rev-parse", "--show-toplevel"]).await?
    };
    let remote = remote_address(folder)
        .await
        .map(|address| normal_remote(&address));
    let name = last_part(remote.as_deref().unwrap_or(&path)).to_string();
    Some(Repo { name, remote, path })
}

/// The address of `origin`, or else of the first remote there is.
async fn remote_address(folder: &Path) -> Option<String> {
    if let Some(address) = git::line(folder, &["config", "--get", "remote.origin.url"]).await {
        return Some(address);
    }
    let all = git::line(folder, &["config", "--get-regexp", r"^remote\..*\.url$"]).await?;
    let (_, address) = all.lines().next()?.split_once(' ')?;
    Some(address.to_string())
}
