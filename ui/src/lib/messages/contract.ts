import type { z } from "zod";
import type { Changed, ContentReply, ErrorMessage, Gone, JsonValue, Methods, ReplyMessage, Row, Stream } from "$lib/generated/api";
import type { failure, result } from "./envelope";
import type { PlannedParams, replySchemas } from "./methods";
import type { changedMessage, goneMessage, streamMessage } from "./notifications";
import type { contentReply } from "./replies";
import type { tableRow } from "./rows";

// Checks each schema against the type that the helper's own code gives, when the types are checked. Nothing here runs.

/**
 * The columns of a schema that the helper doesn't send, or sends as something the schema doesn't take. Of a column that is any JSON to the
 * helper, only the schema knows the shape.
 */
type Misfit<Sent, Taken> = {
  [Column in keyof Taken as string extends Column ? never : Column]-?: Column extends keyof Sent
    ? JsonValue extends Sent[Column]
      ? never
      : Sent[Column] extends Taken[Column]
        ? never
        : Column
    : Column;
} extends infer Columns
  ? Columns[keyof Columns]
  : never;

type SentRow<Table> = Extract<Row, { table: Table }>["row"];
type TakenRow<Table> = Extract<z.input<typeof tableRow>, { table: Table }>["row"];
type TableName = z.input<typeof tableRow>["table"];

type RowMisfits = {
  [Table in TableName as [SentRow<Table>] extends [never] ? Table : [Misfit<SentRow<Table>, TakenRow<Table>>] extends [never] ? never : Table]: [SentRow<Table>] extends [never]
    ? "no such table"
    : Misfit<SentRow<Table>, TakenRow<Table>>;
};

type ReplyMisfit<Name extends keyof Methods> = Misfit<Methods[Name]["result"], z.input<(typeof replySchemas)[Name]>>;

type MessageMisfits = {
  [Name in keyof Methods as [ReplyMisfit<Name>] extends [never] ? never : Name]: ReplyMisfit<Name>;
};

/** What the rows have that the helper is still to send. A column that it starts to send goes from this list. */
interface PlannedColumns {
  chat: "source" | "child";
  subagent: "recent" | "position";
  note: "no such table";
  outside_session: "no such table";
}

type Same<Found extends Listed, Listed> = [Listed] extends [Found] ? true : { listedButFits: Listed };
type Holds<Check extends true> = Check;

/** An error on one of these names the column, the message or the method that no longer fits. */
export type Contract = [
  Holds<Same<RowMisfits, PlannedColumns>>,
  Holds<Same<keyof RowMisfits, keyof PlannedColumns>>,
  Holds<Same<keyof MessageMisfits, never>>,
  Holds<Same<keyof Methods & keyof PlannedParams, never>>,
  Holds<Same<Misfit<Changed, z.input<typeof changedMessage>>, never>>,
  Holds<Same<Misfit<Stream, z.input<typeof streamMessage>>, never>>,
  Holds<Same<Misfit<Gone, z.input<typeof goneMessage>>, never>>,
  Holds<Same<Misfit<ErrorMessage, z.input<typeof failure>>, never>>,
  Holds<Same<Misfit<ReplyMessage, z.input<typeof result>>, never>>,
  Holds<Same<Misfit<ContentReply, z.input<typeof contentReply>>, never>>,
];
