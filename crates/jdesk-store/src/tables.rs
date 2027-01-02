//! The columns of each record table, and how a value passes between SQLite and a row.

use jdesk_core::record::{Row, Table};
use rusqlite::types::{Value as SQLValue, ValueRef};
use rusqlite::{Connection, Params};
use serde_json::{Map, Value};

use crate::StoreError;

/// What a column holds. SQLite has no type for a yes or no, nor for JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Text,
    Integer,
    Real,
    Boolean,
    Json,
}

use Kind::{Boolean, Integer, Json, Real, Text};

pub(crate) type Column = (&'static str, Kind);

/// The tables whose rows go to clients.
pub(crate) const TABLES: [Table; 15] = [
    Table::Chat,
    Table::Project,
    Table::Segment,
    Table::Turn,
    Table::Message,
    Table::ToolCall,
    Table::Subagent,
    Table::Approval,
    Table::Question,
    Table::Summary,
    Table::OutsideSession,
    Table::Usage,
    Table::Layout,
    Table::Artefact,
    Table::ArtefactVersion,
];

/// The tables whose rows have a place in a chat's thread.
pub(crate) const THREAD_TABLES: [Table; 4] = [
    Table::Message,
    Table::ToolCall,
    Table::Approval,
    Table::Question,
];

/// The columns a patch may set. `id` and `change` are left out, because the writer sets them.
pub(crate) fn columns(table: Table) -> &'static [Column] {
    match table {
        Table::Chat => &[
            ("project_id", Text),
            ("folder", Text),
            ("title", Text),
            ("title_by_user", Text),
            ("origin", Text),
            ("parent_chat_id", Text),
            ("parent_turn_id", Text),
            ("trace_whole", Boolean),
            ("mode", Text),
            ("model", Text),
            ("effort", Text),
            ("archived_at", Integer),
            ("seen_change", Integer),
            ("last_error", Text),
            ("auto_summary_turn_id", Text),
            ("state", Text),
            ("queue_held", Boolean),
            ("queue_held_reason", Text),
            ("activity", Text),
            ("generation", Integer),
            ("created_at", Integer),
            ("last_activity_at", Integer),
            ("extra", Json),
        ],
        Table::Project => &[
            ("name", Text),
            ("remote", Text),
            ("path", Text),
            ("extra", Json),
        ],
        Table::Segment => &[
            ("chat_id", Text),
            ("position", Integer),
            ("agent", Text),
            ("session_id", Text),
            ("adapter_version", Text),
            ("engine_version", Text),
            ("options", Json),
            ("commands", Json),
            ("next_line", Integer),
            ("handover_pending", Boolean),
            ("handover_text", Text),
            ("source", Text),
            ("fork_of", Text),
            ("servers", Json),
            ("introduction", Text),
            ("read_cursor", Text),
            ("read_short", Boolean),
            ("messages_only", Boolean),
            ("hidden", Boolean),
            ("started_at", Integer),
            ("ended_at", Integer),
            ("extra", Json),
        ],
        Table::Turn => &[
            ("segment_id", Text),
            ("position", Integer),
            ("kind", Text),
            ("status", Text),
            ("stalled", Boolean),
            ("slept", Boolean),
            ("stop_reason", Text),
            ("error", Text),
            ("cancel_step", Text),
            ("plan", Json),
            ("started_at", Integer),
            ("ended_at", Integer),
            ("extra", Json),
        ],
        Table::Message => &[
            ("turn_id", Text),
            ("chat_id", Text),
            ("position", Integer),
            ("role", Text),
            ("subagent_id", Text),
            ("agent_message_id", Text),
            ("text", Text),
            ("text_bytes", Integer),
            ("content_hash", Text),
            ("attachments", Json),
            ("final", Boolean),
            ("extra", Json),
        ],
        Table::ToolCall => &[
            ("turn_id", Text),
            ("chat_id", Text),
            ("position", Integer),
            ("agent_tool_id", Text),
            ("subagent_id", Text),
            ("kind", Text),
            ("title", Text),
            ("status", Text),
            ("locations", Json),
            ("input_preview", Text),
            ("input_hash", Text),
            ("output_preview", Text),
            ("output_hash", Text),
            ("diffs", Json),
            ("attachments", Json),
            ("long_running", Boolean),
            ("started_at", Integer),
            ("ended_at", Integer),
            ("extra", Json),
        ],
        Table::Subagent => &[
            ("chat_id", Text),
            ("turn_id", Text),
            ("agent_session_id", Text),
            ("agent_tool_id", Text),
            ("title", Text),
            ("kind", Text),
            ("state", Text),
            ("stop_reason", Text),
            ("started_at", Integer),
            ("ended_at", Integer),
            ("extra", Json),
        ],
        Table::Approval => &[
            ("turn_id", Text),
            ("chat_id", Text),
            ("position", Integer),
            ("tool_call_id", Text),
            ("request_id", Json),
            ("subagent_id", Text),
            ("kind", Text),
            ("title", Text),
            ("command", Text),
            ("locations", Json),
            ("options", Json),
            ("asked_at", Integer),
            ("answered_at", Integer),
            ("answer", Json),
            ("extra", Json),
        ],
        Table::Question => &[
            ("turn_id", Text),
            ("chat_id", Text),
            ("position", Integer),
            ("tool_call_id", Text),
            ("request_id", Json),
            ("subagent_id", Text),
            ("message", Text),
            ("options", Json),
            ("asked_at", Integer),
            ("answered_at", Integer),
            ("answer", Json),
            ("extra", Json),
        ],
        Table::Summary => &[
            ("chat_id", Text),
            ("project_id", Text),
            ("agent", Text),
            ("model", Text),
            ("parts", Integer),
            ("raw", Text),
            ("last_turn_id", Text),
            ("written_at", Integer),
        ],
        Table::OutsideSession => &[
            ("agent", Text),
            ("session_id", Text),
            ("project_id", Text),
            ("folder", Text),
            ("title", Text),
            ("updated_at", Integer),
            ("updated_after_load", Integer),
            ("updated_when_read", Integer),
            ("updated_when_failed", Integer),
            ("model", Text),
            ("effort", Text),
            ("chat_id", Text),
            ("hidden", Boolean),
        ],
        Table::Usage => &[
            ("turn_id", Text),
            ("subagent_id", Text),
            ("context_used", Integer),
            ("context_size", Integer),
            ("tokens", Json),
            ("cost", Real),
            ("extra", Json),
        ],
        Table::Layout => &[("layout", Json)],
        Table::Artefact => &[
            ("chat_id", Text),
            ("path", Text),
            ("kind", Text),
            ("scripts_allowed", Boolean),
            ("answers", Json),
            ("sent_answers", Json),
            ("created_at", Integer),
            ("extra", Json),
        ],
        Table::ArtefactVersion => &[
            ("artefact_id", Text),
            ("turn_id", Text),
            ("position", Integer),
            ("content_hash", Text),
            ("size", Integer),
            ("seen_at", Integer),
            ("extra", Json),
        ],
        Table::QueuedPrompt => &[
            ("chat_id", Text),
            ("position", Integer),
            ("text", Text),
            ("attachments", Json),
            ("goes_in", Boolean),
            ("created_at", Integer),
            ("extra", Json),
        ],
    }
}

/// A column that no patch sets. Most are worked out from other tables when a row is read: its name, what it holds and the SQL for it.
type ReadColumn = (&'static str, Kind, &'static str);

fn read_columns(table: Table) -> &'static [ReadColumn] {
    match table {
        Table::Chat => &[
            (
                "agent",
                Text,
                "(SELECT agent FROM segment WHERE chat_id = chat.id ORDER BY position DESC LIMIT 1)",
            ),
            (
                "agents",
                Json,
                "(SELECT json_group_array(agent ORDER BY newest DESC) FROM (
                   SELECT agent, MAX(position) AS newest FROM segment WHERE chat_id = chat.id AND NOT hidden GROUP BY agent
                 ))",
            ),
            (
                "source",
                Text,
                "COALESCE((SELECT source FROM segment WHERE chat_id = chat.id ORDER BY position DESC LIMIT 1), 'live')",
            ),
            (
                "is_shared",
                Boolean,
                "COALESCE(
                   (SELECT session_id FROM segment WHERE chat_id = chat.id ORDER BY position DESC LIMIT 1)
                     = (SELECT session_id FROM outside_session WHERE chat_id = chat.id), 0)",
            ),
            // It takes the place of the column of this name.
            (
                "state",
                Text,
                "(SELECT CASE
                    WHEN chat.state IN ('approval', 'stopping') THEN chat.state
                    WHEN MAX(child.state = 'approval') THEN 'approval'
                    WHEN MAX(child.state = 'question') THEN 'question'
                    ELSE chat.state
                  END FROM chat AS child WHERE child.parent_chat_id = chat.id)",
            ),
            (
                "child",
                Json,
                "CASE WHEN chat.parent_turn_id IS NOT NULL THEN (
                   SELECT json_object(
                     'parent_chat_id', chat.parent_chat_id,
                     'parent_turn_id', chat.parent_turn_id,
                     'prompt', COALESCE(
                       (SELECT text FROM message WHERE turn_id = first.id AND role = 'user' AND subagent_id IS NULL
                        ORDER BY position LIMIT 1),
                       (SELECT text FROM queued_prompt WHERE chat_id = chat.id ORDER BY position LIMIT 1),
                       ''),
                     'status', CASE
                       WHEN first.status IS NOT NULL THEN first.status
                       WHEN chat.last_error IS NOT NULL THEN 'failed'
                       WHEN chat.queue_held_reason = 'agent_stopped' THEN 'cut_short'
                       WHEN chat.queue_held_reason = 'cancelled' THEN 'cancelled'
                       WHEN NOT EXISTS (SELECT 1 FROM queued_prompt WHERE chat_id = chat.id) THEN 'cancelled'
                       ELSE 'running'
                     END,
                     'started_at', COALESCE(first.started_at, chat.created_at),
                     'ended_at', first.ended_at
                   )
                   FROM (SELECT 1) LEFT JOIN turn AS first ON first.id = (
                     SELECT turn.id FROM turn JOIN segment ON segment.id = turn.segment_id
                     WHERE segment.chat_id = chat.id ORDER BY segment.position, turn.position LIMIT 1
                   )
                 ) END",
            ),
            // An answer that waits to be sent is on the question that it is for.
            (
                "queue",
                Json,
                "(SELECT json_group_array(
                    json_object('id', id, 'text', text, 'attachments', json(attachments),
                      'goes_in', json(iif(goes_in, 'true', 'false'))) ORDER BY position
                  ) FROM queued_prompt WHERE chat_id = chat.id AND id NOT LIKE '%-answer')",
            ),
            (
                "turn_started_at",
                Integer,
                "(SELECT turn.started_at FROM turn JOIN segment ON segment.id = turn.segment_id
                  WHERE turn.status = 'running' AND segment.chat_id = chat.id
                  ORDER BY segment.position DESC, turn.position DESC LIMIT 1)",
            ),
            // A write sets it with `last_activity_at`, so no patch can name it.
            ("activity_change", Integer, "chat.activity_change"),
        ],
        Table::ToolCall => &[
            (
                "subagent_title",
                Text,
                "(SELECT title FROM subagent WHERE id = tool_call.subagent_id)",
            ),
            (
                "has_text",
                Boolean,
                "(tool_call.input_preview IS NOT NULL OR tool_call.output_preview IS NOT NULL \
                 OR tool_call.input_hash IS NOT NULL OR tool_call.output_hash IS NOT NULL)",
            ),
        ],
        Table::Turn => &[(
            "prompt_start",
            Text,
            "(SELECT substr(text, 1, 300) FROM message
              WHERE turn_id = turn.id AND role = 'user' AND subagent_id IS NULL ORDER BY position LIMIT 1)",
        )],
        Table::Subagent => &[
            (
                "position",
                Integer,
                "COALESCE(
                   (SELECT MIN(position) FROM tool_call
                    WHERE turn_id = subagent.turn_id AND agent_tool_id = subagent.agent_tool_id),
                   (SELECT MIN(position) FROM message WHERE subagent_id = subagent.id),
                   (SELECT MIN(position) FROM tool_call WHERE subagent_id = subagent.id),
                   (SELECT MIN(position) FROM message WHERE turn_id = subagent.turn_id))",
            ),
            // The prompt is the first message, and the answer is the last one.
            (
                "prompt_start",
                Text,
                "(SELECT CASE role WHEN 'user' THEN substr(text, 1, 300) END FROM message
                  WHERE subagent_id = subagent.id ORDER BY position LIMIT 1)",
            ),
            (
                "answer_start",
                Text,
                "(SELECT CASE WHEN role = 'agent' AND subagent.state != 'running' THEN substr(text, 1, 300) END
                  FROM message WHERE subagent_id = subagent.id ORDER BY position DESC LIMIT 1)",
            ),
            (
                "parent_subagent_id",
                Text,
                "(SELECT parent.id FROM subagent AS parent
                  WHERE parent.chat_id = subagent.chat_id
                    AND parent.agent_session_id = json_extract(subagent.extra, '$.parentSessionId'))",
            ),
            ("model", Text, "json_extract(extra, '$.chosen.model')"),
            ("effort", Text, "json_extract(extra, '$.chosen.effort')"),
        ],
        Table::Approval => &[(
            "subagent_title",
            Text,
            "(SELECT title FROM subagent WHERE id = approval.subagent_id)",
        )],
        Table::Question => &[(
            "subagent_title",
            Text,
            "(SELECT title FROM subagent WHERE id = question.subagent_id)",
        )],
        _ => &[],
    }
}

/// Turns a patch's value into what SQLite stores. `None` when the value does not suit the column.
pub(crate) fn to_sql(kind: Kind, value: &Value) -> Option<SQLValue> {
    if value.is_null() {
        return Some(SQLValue::Null);
    }
    match kind {
        Kind::Text => value.as_str().map(|text| SQLValue::Text(text.to_string())),
        Kind::Integer => value.as_i64().map(SQLValue::Integer),
        Kind::Real => value.as_f64().map(SQLValue::Real),
        Kind::Boolean => value
            .as_bool()
            .map(|flag| SQLValue::Integer(i64::from(flag))),
        Kind::Json => Some(SQLValue::Text(value.to_string())),
    }
}

fn from_sql(kind: Kind, value: ValueRef) -> Result<Value, StoreError> {
    let value = match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(number) if kind == Kind::Boolean => Value::from(number != 0),
        ValueRef::Integer(number) => Value::from(number),
        ValueRef::Real(number) => Value::from(number),
        ValueRef::Text(text) if kind == Kind::Json => {
            serde_json::from_slice(text).map_err(StoreError::BadRow)?
        }
        ValueRef::Text(text) => Value::from(String::from_utf8_lossy(text)),
        // No record table has a column of bytes.
        ValueRef::Blob(_) => Value::Null,
    };
    Ok(value)
}

/// Reads the rows of `table` that `rest` picks: the SQL that follows `FROM <table>`.
pub(crate) fn read_rows(
    connection: &Connection,
    table: Table,
    rest: &str,
    parameters: impl Params,
) -> Result<Vec<Row>, StoreError> {
    let mut columns: Vec<Column> = vec![("id", Kind::Text), ("change", Kind::Integer)];
    columns.extend(self::columns(table));
    let table_name = table.name();
    let mut list: Vec<String> = columns
        .iter()
        .map(|(column, _)| format!("{table_name}.{column}"))
        .collect();
    for (column, kind, sql) in read_columns(table) {
        columns.push((column, *kind));
        list.push(sql.to_string());
    }
    let sql = format!("SELECT {} FROM {table_name} {rest}", list.join(", "));

    let mut statement = connection.prepare_cached(&sql)?;
    let mut found = statement.query(parameters)?;
    let mut rows = Vec::new();
    while let Some(sql_row) = found.next()? {
        let mut fields = Map::new();
        for (index, (column, kind)) in columns.iter().enumerate() {
            fields.insert(
                column.to_string(),
                from_sql(*kind, sql_row.get_ref(index)?)?,
            );
        }
        let row = serde_json::json!({ "table": table_name, "row": fields });
        rows.push(serde_json::from_value(row).map_err(StoreError::BadRow)?);
    }
    Ok(rows)
}
