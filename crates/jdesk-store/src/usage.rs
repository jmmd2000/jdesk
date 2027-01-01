//! Each agent's account and its plan's meters, and what one chat has used.

use jdesk_core::agent::Account;
use jdesk_core::api::{AgentTokens, ChatUsage};
use jdesk_core::quota::{MeterNews, QuotaMeter};
use jdesk_core::record::Agent;
use rusqlite::types::Type;
use rusqlite::{OptionalExtension, Row as SQLRow};

use crate::{Database, Reader, StoreError};

impl Database {
    /// Takes the figures that an agent sent in one of a chat's segments. They replace all that is kept of the pools
    /// they are about, so a meter that a pool no longer has goes.
    pub(crate) fn save_meters(
        &mut self,
        segment_id: &str,
        meters: &[MeterNews],
        at: i64,
    ) -> Result<(), StoreError> {
        let agent: String = self.connection.query_row(
            "SELECT agent FROM segment WHERE id = ?1",
            [segment_id],
            |row| row.get(0),
        )?;
        self.replace_meters(&agent, meters, at)
    }

    /// Takes the figures that an agent gave outside any chat, in the same way.
    pub fn save_plan_meters(
        &mut self,
        agent: Agent,
        meters: &[MeterNews],
        at: i64,
    ) -> Result<(), StoreError> {
        self.replace_meters(agent.name(), meters, at)
    }

    fn replace_meters(
        &mut self,
        agent: &str,
        meters: &[MeterNews],
        at: i64,
    ) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        for meter in meters {
            transaction.execute(
                "DELETE FROM quota WHERE agent = ?1 AND pool = ?2",
                [agent, &meter.pool],
            )?;
        }
        for meter in meters {
            transaction.execute(
                "INSERT OR REPLACE INTO quota
                 (agent, pool, meter, label, window, used_percent, resets_at, state, seen_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                (
                    agent,
                    &meter.pool,
                    &meter.meter,
                    &meter.label,
                    &meter.window,
                    meter.used_percent,
                    meter.resets_at,
                    &meter.state,
                    at,
                ),
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Takes the account that an agent told of in one of a chat's segments.
    pub(crate) fn save_account(
        &self,
        segment_id: &str,
        account: &Account,
        at: i64,
    ) -> Result<bool, StoreError> {
        let changed = self.connection.execute(
            "INSERT INTO account (agent, plan, seen_at)
             SELECT agent, ?2, ?3 FROM segment WHERE id = ?1
             ON CONFLICT (agent) DO UPDATE SET plan = excluded.plan, seen_at = excluded.seen_at
             WHERE account.plan IS NOT excluded.plan",
            (segment_id, &account.plan, at),
        )?;
        Ok(changed > 0)
    }

    pub fn save_agent_account(
        &self,
        agent: Agent,
        account: &Account,
        at: i64,
    ) -> Result<bool, StoreError> {
        let changed = self.connection.execute(
            "INSERT INTO account (agent, plan, seen_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (agent) DO UPDATE SET plan = excluded.plan, seen_at = excluded.seen_at
             WHERE account.plan IS NOT excluded.plan",
            (agent.name(), &account.plan, at),
        )?;
        Ok(changed > 0)
    }

    /// Keeps whether the agent's stored sign-in works. Gives whether that is news.
    pub fn save_sign_in(
        &self,
        agent: Agent,
        is_signed_in: bool,
        at: i64,
    ) -> Result<bool, StoreError> {
        let changed = self.connection.execute(
            "INSERT INTO account (agent, is_signed_in, seen_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (agent) DO UPDATE SET is_signed_in = excluded.is_signed_in
             WHERE is_signed_in IS NOT excluded.is_signed_in",
            (agent.name(), is_signed_in, at),
        )?;
        Ok(changed > 0)
    }
}

impl Reader {
    /// The newest figure of each meter of each agent's plan.
    pub fn quota(&self) -> Result<Vec<QuotaMeter>, StoreError> {
        let meters = self
            .connection
            .prepare_cached(
                "SELECT agent, pool, meter, label, window, used_percent, resets_at, state, seen_at
                 FROM quota ORDER BY agent, pool, meter",
            )?
            .query_map([], read_meter)?
            .collect::<Result<Vec<QuotaMeter>, rusqlite::Error>>()?;
        Ok(meters)
    }

    /// When the agent last gave a figure of its plan. `None` when it never has.
    pub fn quota_seen_at(&self, agent: Agent) -> Result<Option<i64>, StoreError> {
        let seen_at = self
            .connection
            .prepare_cached("SELECT MAX(seen_at) FROM quota WHERE agent = ?1")?
            .query_row([agent.name()], |row| row.get(0))?;
        Ok(seen_at)
    }

    /// The name of the plan that the agent's account is on. `None` until the agent has told of one.
    pub fn plan(&self, agent: Agent) -> Result<Option<String>, StoreError> {
        let plan: Option<Option<String>> = self
            .connection
            .prepare_cached("SELECT plan FROM account WHERE agent = ?1")?
            .query_row([agent.name()], |row| row.get(0))
            .optional()?;
        Ok(plan.flatten())
    }

    /// Whether the agent's stored sign-in worked when it was last used. `None` when it has not been used yet.
    pub fn is_signed_in(&self, agent: Agent) -> Result<Option<bool>, StoreError> {
        let is_signed_in: Option<Option<bool>> = self
            .connection
            .prepare_cached("SELECT is_signed_in FROM account WHERE agent = ?1")?
            .query_row([agent.name()], |row| row.get(0))
            .optional()?;
        Ok(is_signed_in.flatten())
    }

    /// What a chat has used. `None` when there is no such chat.
    pub fn chat_usage(&mut self, chat_id: &str) -> Result<Option<ChatUsage>, StoreError> {
        let snapshot = self.connection.transaction()?;
        let is_known = snapshot
            .prepare_cached("SELECT 1 FROM chat WHERE id = ?1")?
            .exists([chat_id])?;
        if !is_known {
            return Ok(None);
        }
        // A subagent has a context of its own, which says nothing of the chat's.
        let context: Option<(i64, Option<i64>)> = snapshot
            .query_row(
                "SELECT usage.context_used, usage.context_size FROM usage
                 JOIN turn ON turn.id = usage.turn_id JOIN segment ON segment.id = turn.segment_id
                 WHERE segment.chat_id = ?1 AND usage.subagent_id IS NULL AND usage.context_used IS NOT NULL
                 ORDER BY segment.position DESC, turn.position DESC LIMIT 1",
                [chat_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        // ACP counts what is written to the cache apart. It was read for the first time all the same.
        let tokens = snapshot
            .prepare_cached(
                "SELECT segment.agent,
                   SUM(COALESCE(usage.tokens ->> '$.total.inputTokens', 0)
                     + COALESCE(usage.tokens ->> '$.total.cachedWriteTokens', 0)),
                   SUM(COALESCE(usage.tokens ->> '$.total.cachedReadTokens', 0)),
                   SUM(COALESCE(usage.tokens ->> '$.total.outputTokens', 0))
                 FROM usage JOIN turn ON turn.id = usage.turn_id JOIN segment ON segment.id = turn.segment_id
                 WHERE segment.chat_id = ?1 AND usage.tokens IS NOT NULL
                 GROUP BY segment.agent ORDER BY MIN(segment.position)",
            )?
            .query_map([chat_id], |row| {
                Ok(AgentTokens {
                    agent: read_agent(row)?,
                    input: row.get(1)?,
                    cached: row.get(2)?,
                    output: row.get(3)?,
                })
            })?
            .collect::<Result<Vec<AgentTokens>, rusqlite::Error>>()?;
        Ok(Some(ChatUsage {
            context_used: context.map(|(used, _)| used),
            context_size: context.and_then(|(_, size)| size),
            tokens,
        }))
    }
}

fn read_meter(row: &SQLRow) -> Result<QuotaMeter, rusqlite::Error> {
    Ok(QuotaMeter {
        agent: read_agent(row)?,
        news: MeterNews {
            pool: row.get(1)?,
            meter: row.get(2)?,
            label: row.get(3)?,
            window: row.get(4)?,
            used_percent: row.get(5)?,
            resets_at: row.get(6)?,
            state: row.get(7)?,
        },
        seen_at: row.get(8)?,
    })
}

/// Reads the agent in the first column.
fn read_agent(row: &SQLRow) -> Result<Agent, rusqlite::Error> {
    let name: String = row.get(0)?;
    let agent = Agent::ALL.into_iter().find(|agent| agent.name() == name);
    agent.ok_or_else(|| {
        let reason = format!("there is no agent {name:?}").into();
        rusqlite::Error::FromSqlConversionFailure(0, Type::Text, reason)
    })
}

#[cfg(test)]
mod tests {
    use jdesk_core::record::Table;
    use serde_json::{Value, json};

    use super::*;
    use crate::testing::{chat, folder, patch, segment, turn};

    fn meter(pool: &str, meter: &str, used: f64) -> MeterNews {
        MeterNews {
            pool: pool.to_string(),
            meter: meter.to_string(),
            label: "Limit".to_string(),
            window: None,
            used_percent: Some(used),
            resets_at: None,
            state: None,
        }
    }

    #[test]
    fn news_of_a_pool_replaces_its_meters_and_leaves_the_other_pools() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        let mut codex = segment("codex", "one", 2);
        codex.fields.insert("agent".to_string(), json!("codex"));
        database
            .write(&[chat("one", 1), segment("claude", "one", 1), codex])
            .unwrap();
        let mut save = |segment: &str, meters: &[MeterNews], at: i64| {
            database.save_meters(segment, meters, at).unwrap();
        };
        let first = [
            meter("plan", "day", 1.0),
            meter("plan", "week", 2.0),
            meter("extra", "", 3.0),
        ];
        save("claude", &first, 1);
        save("codex", &[meter("plan", "day", 4.0)], 2);
        save("claude", &[meter("plan", "week", 5.0)], 3);

        let kept: Vec<(Agent, String, Option<f64>, i64)> = Reader::open(&folder)
            .unwrap()
            .quota()
            .unwrap()
            .into_iter()
            .map(|one| {
                (
                    one.agent,
                    format!("{} {}", one.news.pool, one.news.meter),
                    one.news.used_percent,
                    one.seen_at,
                )
            })
            .collect();
        assert_eq!(
            kept,
            [
                (Agent::Claude, "extra ".to_string(), Some(3.0), 1),
                (Agent::Claude, "plan week".to_string(), Some(5.0), 3),
                (Agent::Codex, "plan day".to_string(), Some(4.0), 2),
            ]
        );
    }

    #[test]
    fn a_chat_adds_up_its_turns_and_shows_the_context_of_the_newest() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let mut database = Database::open(&folder).unwrap();
        let usage = |id: &str, turn_id: &str, fields: Value| {
            let mut row = patch(Table::Usage, id, fields);
            row.fields.insert("turn_id".to_string(), json!(turn_id));
            row
        };
        let tokens = |input: i64, output: i64| {
            json!({ "total": {
                "inputTokens": input, "cachedWriteTokens": 100, "cachedReadTokens": 7, "outputTokens": output,
            }})
        };
        let mut codex = segment("s2", "one", 2);
        codex.fields.insert("agent".to_string(), json!("codex"));
        database
            .write(&[
                chat("one", 1),
                chat("two", 1),
                segment("s1", "one", 1),
                codex,
                turn("t1", "s1", 1),
                turn("t2", "s1", 2),
                turn("t3", "s2", 1),
                patch(
                    Table::Subagent,
                    "child",
                    json!({ "chat_id": "one", "turn_id": "t3", "state": "idle", "started_at": 1 }),
                ),
                usage(
                    "u1",
                    "t1",
                    json!({ "context_used": 10, "context_size": 50, "tokens": tokens(1, 2) }),
                ),
                usage("u2", "t2", json!({ "tokens": tokens(3, 4) })),
                usage(
                    "u3",
                    "t3",
                    json!({ "context_used": 20, "context_size": 80, "tokens": tokens(5, 6) }),
                ),
                usage(
                    "u4",
                    "t3",
                    json!({ "context_used": 1, "subagent_id": "child" }),
                ),
            ])
            .unwrap();

        let mut reader = Reader::open(&folder).unwrap();
        let used = reader.chat_usage("one").unwrap().unwrap();
        assert_eq!((used.context_used, used.context_size), (Some(20), Some(80)));
        let line = |agent, input, cached, output| AgentTokens {
            agent,
            input,
            cached,
            output,
        };
        assert_eq!(
            used.tokens,
            [
                line(Agent::Claude, 204, 14, 6),
                line(Agent::Codex, 105, 7, 6)
            ]
        );
        let unused = reader.chat_usage("two").unwrap().unwrap();
        assert_eq!((unused.context_used, unused.tokens), (None, vec![]));
        assert_eq!(reader.chat_usage("none").unwrap(), None);
    }
}
