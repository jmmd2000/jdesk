import type { Artefact } from "$lib/data/rowStore";
import type { ArtefactRow, ArtefactVersionRow } from "$lib/messages/rows";

type Kind = ArtefactRow["kind"];

/** How the pane shows a version. A `page` goes in a sandboxed frame, and a `download` is only named. */
export type Display = "markdown" | "text" | "image" | "page" | "download" | "empty";

const megabyte = 1024 * 1024;
/** Drawing more Markdown than this would hold up the window. It is shown as text. */
export const markdownLimit = megabyte / 2;
export const textLimit = 2 * megabyte;
export const imageLimit = 25 * megabyte;
/** A larger page has no small picture, because each one is the whole page. */
export const pagePictureLimit = megabyte;

export const kindNames: Record<Kind, string> = { markdown: "Markdown", image: "Image", text: "Text", html: "Web page", other: "File" };

export function chooseDisplay(kind: Kind, size: number): Display {
  if (size === 0) return "empty";
  switch (kind) {
    case "markdown":
      if (size <= markdownLimit) return "markdown";
      return size <= textLimit ? "text" : "download";
    case "text":
      return size <= textLimit ? "text" : "download";
    case "image":
      return size <= imageLimit ? "image" : "download";
    case "html":
      return "page";
    case "other":
      return "download";
  }
}

/** Whether the pane has a second view, with the text that a page or Markdown is written in. */
export function hasCode(kind: Kind, size: number): boolean {
  return (kind === "html" || kind === "markdown") && size > 0 && size <= textLimit;
}

export function newestVersion({ versions }: Artefact): ArtefactVersionRow {
  return versions[versions.length - 1];
}

/** The version at the position that an address names, or the newest one when it names none that exists. */
export function pickVersion(artefact: Artefact, position: string | null): ArtefactVersionRow {
  return artefact.versions.find(version => String(version.position) === position) ?? newestVersion(artefact);
}
