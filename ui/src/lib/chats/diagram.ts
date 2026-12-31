import DOMPurify, { type Config } from "dompurify";

export interface Drawing {
  /** Safe to put in the page. */
  picture: Element;
  /** In CSS pixels, at full size. */
  width: number;
}

/** Shapes and text only: no links, no pictures from elsewhere, and no names that the page's own styles could match. */
const cleaning: Config = {
  USE_PROFILES: { svg: true },
  FORBID_TAGS: ["a", "image", "style", "filter"],
  FORBID_ATTR: ["class", "id"],
  ALLOW_DATA_ATTR: false,
  ADD_ATTR: ["data-style"],
  ADD_URI_SAFE_ATTR: ["data-style"],
  RETURN_DOM: true,
};

/** The page's policy refuses a `style` attribute that is parsed, and allows one that is set. So each has another name until then. */
function renameStyles(svg: string): string {
  return svg.replace(/<[^>]+>/g, tag => tag.replaceAll(' style="', ' data-style="'));
}

/** A style with an address is left out. */
function setStyles(holder: HTMLElement): void {
  for (const element of holder.querySelectorAll<SVGElement>("[data-style]")) {
    const style = element.dataset.style ?? "";
    delete element.dataset.style;
    if (!/url\(/i.test(style)) element.style.cssText = style;
  }
}

let drawn = 0;

/** Draws a Mermaid diagram. It fails with what is wrong in the source. Its colours are the `--mermaid-` properties of the element that it is put in. */
export async function drawDiagram(source: string, isDark: boolean): Promise<Drawing> {
  const { default: mermaid } = await import("mermaid");
  mermaid.initialize({ startOnLoad: false, securityLevel: "strict", theme: "base", themeVariables: { darkMode: isDark }, look: "classic" });
  const { svg, width } = await mermaid.render(`diagram-${(drawn += 1)}`, source);
  const holder = DOMPurify.sanitize(renameStyles(svg), cleaning) as unknown as HTMLElement;
  setStyles(holder);
  const picture = holder.firstElementChild;
  if (!picture) throw new Error("Nothing was drawn");
  return { picture, width };
}
