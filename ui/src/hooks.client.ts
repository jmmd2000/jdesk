import type { HandleClientError } from "@sveltejs/kit";
import { keepPageSecret } from "$lib/data/signIn";
import { pageLog } from "$lib/helper.svelte";
import { describeError } from "$lib/pageLog/pageLines";
import { watchPage } from "$lib/pageLog/watchPage";

const notFound = 404;

export function init(): void {
  watchPage();
  keepPageSecret();
}

export const handleError: HandleClientError = ({ error, status }) => {
  console.error(error);
  if (status !== notFound) pageLog.note(describeError("a page could not be opened", error));
};
