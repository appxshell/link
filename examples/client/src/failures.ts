// What went wrong, in words for a person, by the codes in docs/reference/link.md.

import { t } from "nsh/i18n";

const FAILURES = [
  "ERR_LINK_INVALID_CODE",
  "ERR_LINK_USED",
  "ERR_LINK_EXPIRED",
  "ERR_LINK_UNKNOWN_CODE",
  "ERR_LINK_UNREACHABLE",
  "ERR_LINK_HOST_FAILED",
  "ERR_LINK_NOT_UNDERSTOOD",
  "ERR_LINK_NOT_SAVED",
  "ERR_LINK_NOT_PAIRED",
  "ERR_LINK_INTERRUPTED",
  "ERR_LINK_NOT_ALLOWED",
  "ERR_LINK_UNKNOWN_DEVICE",
] as const;

/** What went wrong, for a person to read. */
export function inWords(error: unknown): string {
  const code = error instanceof Error && "code" in error ? error.code : undefined;
  const known = FAILURES.find((failure) => failure === code);
  if (known) return t(`failures.${known}`);
  return error instanceof Error ? error.message : String(error);
}
