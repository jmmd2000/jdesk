const fragmentForm = /^#open=\/(?:(desk)|chat\/([a-zA-Z0-9-]{1,64}))$/;

/** The page that the Windows window asks for in the address, so that the interface goes there without loading again. A null `chatID` is the Desk. */
export function readAskedPlace(fragment: string): { chatID: string | null } | null {
  const match = fragmentForm.exec(fragment);
  return match && { chatID: match[2] ?? null };
}
