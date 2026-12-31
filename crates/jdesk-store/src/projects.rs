//! Finds the project that a repo belongs to.

use jdesk_core::record::{Patch, Table};
use rusqlite::{OptionalExtension, Params};
use serde_json::{Map, json};

use crate::{Database, StoreError, Written};

/// A git repo as it was found on the disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    pub name: String,
    /// The address of its remote, in its normal form. `None` for a repo with no remote.
    pub remote: Option<String>,
    pub path: String,
}

impl Database {
    /// The ID of the repo's project. A repo that is new gets one with `new_id`, and what was written comes with it.
    ///
    /// Two copies of a repo with one remote are one project. A repo with no remote is known by its path, and it stays
    /// the same project when it gets a remote.
    pub fn project_of(
        &mut self,
        repo: &Repo,
        new_id: String,
    ) -> Result<(String, Option<Written>), StoreError> {
        let mut known = None;
        if let Some(remote) = &repo.remote {
            known = self.find_project("remote = ?1", [remote])?;
        }
        if let Some(id) = known {
            return Ok((id, None));
        }
        if let Some(id) = self.find_project("remote IS NULL AND path = ?1", [&repo.path])? {
            let Some(remote) = &repo.remote else {
                return Ok((id, None));
            };
            let fields = Map::from_iter([("remote".to_string(), json!(remote))]);
            let written = self.write_project(&id, fields)?;
            return Ok((id, Some(written)));
        }

        let fields = Map::from_iter([
            ("name".to_string(), json!(repo.name)),
            ("remote".to_string(), json!(repo.remote)),
            ("path".to_string(), json!(repo.path)),
        ]);
        let written = self.write_project(&new_id, fields)?;
        Ok((new_id, Some(written)))
    }

    fn find_project(
        &self,
        condition: &str,
        parameters: impl Params,
    ) -> Result<Option<String>, StoreError> {
        let sql = format!("SELECT id FROM project WHERE {condition}");
        let id = self
            .connection
            .query_row(&sql, parameters, |row| row.get(0))
            .optional()?;
        Ok(id)
    }

    fn write_project(
        &mut self,
        id: &str,
        fields: Map<String, serde_json::Value>,
    ) -> Result<Written, StoreError> {
        self.write(&[Patch {
            table: Table::Project,
            id: id.to_string(),
            fields,
        }])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::folder;

    #[test]
    fn a_repo_is_one_project_wherever_it_is_and_once_it_gets_a_remote() {
        let parent = tempfile::tempdir().unwrap();
        let mut database = Database::open(&folder(&parent)).unwrap();
        let mut count = 0;
        let mut project = |remote: Option<&str>, path: &str| {
            count += 1;
            let repo = Repo {
                name: "lists".to_string(),
                remote: remote.map(str::to_string),
                path: path.to_string(),
            };
            let (id, written) = database.project_of(&repo, format!("new-{count}")).unwrap();
            (id, written.is_some())
        };
        let known = |id: &str, is_written: bool| (id.to_string(), is_written);
        let remote = Some("example.com/team/lists");

        assert_eq!(project(None, "/work/lists"), known("new-1", true));
        assert_eq!(project(None, "/work/lists"), known("new-1", false));
        assert_eq!(project(None, "/work/other"), known("new-3", true));
        assert_eq!(project(remote, "/work/lists"), known("new-1", true));
        assert_eq!(project(remote, "/copy/lists"), known("new-1", false));
        // Another repo in the place where the first one was.
        assert_eq!(project(None, "/work/lists"), known("new-6", true));
        assert_eq!(
            project(Some("example.com/team/new"), "/work/lists"),
            known("new-6", true)
        );
    }
}
