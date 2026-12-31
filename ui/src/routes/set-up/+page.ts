import { redirect } from "@sveltejs/kit";
import { resolve } from "$app/paths";
import { setUpAnchor } from "$lib/setUp/setUpAnchor";

export function load(): never {
  redirect(307, `${resolve("/settings")}#${setUpAnchor}`);
}
