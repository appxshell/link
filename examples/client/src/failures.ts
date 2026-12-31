// What went wrong, in words for a person, by the codes in docs/reference/link.md.

import { t } from "nsh/i18n";

/** How the person says which host to join. */
export type By = "link" | "code";

const FAILURES = [
  "ERR_LINK_INVALID_LINK",
  "ERR_LINK_USED",
  "ERR_LINK_EXPIRED",
  "ERR_LINK_UNKNOWN_INVITATION",
  "ERR_LINK_UNREACHABLE",
  "ERR_LINK_HOST_FAILED",
  "ERR_LINK_NOT_UNDERSTOOD",
  "ERR_LINK_NOT_SAVED",
  "ERR_LINK_NOT_PAIRED",
  "ERR_LINK_INTERRUPTED",
  "ERR_LINK_NOT_ALLOWED",
  "ERR_LINK_UNKNOWN_DEVICE",
] as const;

/** Said otherwise after a short code. */
const CODE_FAILURES = [
  "ERR_LINK_INVALID_CODE",
  "ERR_LINK_NO_DISCOVERY",
  "ERR_LINK_DISCOVERY_UNREACHABLE",
  "ERR_LINK_CODE_NOT_FOUND",
  "ERR_LINK_WRONG_CODE",
  "ERR_LINK_CODE_VOID",
  "ERR_LINK_USED",
  "ERR_LINK_EXPIRED",
  "ERR_LINK_UNREACHABLE",
] as const;

/** The code of one of link's errors, or nothing. */
export function codeOf(error: unknown): string {
  return error instanceof Error && "code" in error && typeof error.code === "string" ? error.code : "";
}

/** What went wrong, for a person to read. */
export function inWords(error: unknown, by: By = "link"): string {
  const code = codeOf(error);
  const afterCode = by === "code" ? CODE_FAILURES.find((known) => known === code) : undefined;
  if (afterCode) return t(`code_failures.${afterCode}`);
  const known = FAILURES.find((failure) => failure === code);
  if (known) return t(`failures.${known}`);
  return error instanceof Error ? error.message : String(error);
}
