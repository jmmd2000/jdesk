import type { SearchHit } from "$lib/messages/replies";

/** Cuts a title or a name at each place that holds the text, in any case. */
export function matchPieces(name: string, wanted: string): SearchHit["snippet"] {
  if (wanted === "") return [{ text: name, is_match: false }];
  // A pattern in brackets leaves each match in the list, between the parts around it.
  const parts = name.split(new RegExp(`(${RegExp.escape(wanted)})`, "iu"));
  return parts.map((text, index) => ({ text, is_match: index % 2 === 1 })).filter(piece => piece.text !== "");
}
