// What the person reads when a message or a count fails. Pairing's own failures are the connection UI's.

import { t } from "nsh/i18n";

/** What went wrong, for a person to read. */
export function inWords(error: unknown): string {
  if (!(error instanceof Error)) return String(error);
  switch ("code" in error ? error.code : undefined) {
    case "ERR_LINK_UNREACHABLE":
      return t("failures.ERR_LINK_UNREACHABLE");
    case "ERR_LINK_NOT_PAIRED":
      return t("failures.ERR_LINK_NOT_PAIRED");
    case "ERR_LINK_INTERRUPTED":
      return t("failures.ERR_LINK_INTERRUPTED");
    default:
      return error.message;
  }
}
