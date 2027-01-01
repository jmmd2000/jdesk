import { version as build } from "$app/environment";
import { readBrowser } from "./pageLines";

/** Which page this is, for the helper's log and for a report. */
export const pageSource = { build, browser: readBrowser(navigator.userAgent) };
