//! The images that the user has given to MCP servers, by the name of the server.

use jdesk_core::api::ServerImage;

use crate::{Database, Reader, StoreError};

impl Database {
    /// Replaces the image of the servers with this name. `None` takes it away. The sweep deletes the old file.
    /// Fails with `ContentMissing` when there is no content file with this hash.
    pub fn set_server_image(&self, server: &str, hash: Option<&str>) -> Result<(), StoreError> {
        match hash {
            Some(hash) => {
                // The sweep may have deleted the file since it was read, and its `content` row went with it.
                let saved = self.connection.execute(
                    "INSERT OR REPLACE INTO server_image (server, content_hash)
                     SELECT ?1, hash FROM content WHERE hash = ?2",
                    [server, hash],
                )?;
                if saved == 0 {
                    return Err(StoreError::ContentMissing(hash.to_string()));
                }
            }
            None => {
                self.connection
                    .execute("DELETE FROM server_image WHERE server = ?1", [server])?;
            }
        }
        Ok(())
    }
}

impl Reader {
    pub fn server_images(&self) -> Result<Vec<ServerImage>, StoreError> {
        let images = self
            .connection
            .prepare_cached("SELECT server, content_hash FROM server_image ORDER BY server")?
            .query_map([], |row| {
                Ok(ServerImage {
                    server: row.get(0)?,
                    hash: row.get(1)?,
                })
            })?
            .collect::<Result<Vec<ServerImage>, rusqlite::Error>>()?;
        Ok(images)
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;
    use crate::testing::folder;
    use crate::{ContentStore, StopSign};

    #[test]
    fn a_file_stays_while_it_is_the_image_of_a_server() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        let contents = ContentStore::new(&folder);
        let first = contents.save(&database, b"first", 1).unwrap();
        let second = contents.save(&database, b"second", 1).unwrap();
        let later = SystemTime::now() + Duration::from_secs(2 * 60 * 60);
        let sweep = |database: &mut Database| {
            contents
                .sweep(database, later, &StopSign::default())
                .unwrap()
        };

        database.set_server_image("tides", Some(&first)).unwrap();
        database.set_server_image("lamps", Some(&first)).unwrap();
        database.set_server_image("bells", Some(&second)).unwrap();
        assert_eq!(sweep(&mut database), 0);

        database.set_server_image("tides", Some(&second)).unwrap();
        assert_eq!(sweep(&mut database), 0);
        database.set_server_image("lamps", None).unwrap();
        assert_eq!(sweep(&mut database), 1);
        let gone = database.set_server_image("lamps", Some(&first));
        assert!(matches!(gone, Err(StoreError::ContentMissing(_))));

        let images = Reader::open(&folder).unwrap().server_images().unwrap();
        let image = |server: &str| ServerImage {
            server: server.to_string(),
            hash: second.clone(),
        };
        assert_eq!(images, [image("bells"), image("tides")]);
    }
}
