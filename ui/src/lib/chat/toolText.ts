import { z } from "zod";

const toolText = z.object({ input: z.string().nullable(), output: z.string().nullable(), has_more: z.boolean() });
export type ToolText = z.infer<typeof toolText>;

export async function readToolText(id: string, all: boolean, signal?: AbortSignal): Promise<ToolText> {
  const response = await fetch(`/tool-calls/${encodeURIComponent(id)}${all ? "?all=true" : ""}`, { signal });
  if (!response.ok) throw new Error(`The helper answered ${response.status}`);
  return toolText.parse(await response.json());
}
