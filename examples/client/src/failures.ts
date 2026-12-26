// What the person reads when link fails, by the codes in docs/reference/link.md.

const WORDS: Record<string, string> = {
  ERR_LINK_INVALID_LINK: "This is not a pairing link, or it comes from a newer version.",
  ERR_LINK_USED: "This invitation has already been used. Make a new link on the computer.",
  ERR_LINK_EXPIRED: "This invitation has expired. Make a new link on the computer.",
  ERR_LINK_UNKNOWN_INVITATION: "The computer doesn't know this invitation any more. Make a new link on the computer.",
  ERR_LINK_UNREACHABLE: "The computer can't be reached. Check that it is running and that both devices are online.",
  ERR_LINK_HOST_FAILED: "The computer couldn't save the pairing. Look at its screen, then use the same link again.",
  ERR_LINK_NOT_SAVED: "This device couldn't save the change. Free some space, then try again.",
  ERR_LINK_NOT_PAIRED: "The computer has removed this device. Join it again with a new link.",
  ERR_LINK_INTERRUPTED: "The connection ended before the answer came. The computer may have the message.",
};

/** What went wrong, for a person to read. */
export function inWords(error: unknown): string {
  if (!(error instanceof Error)) return String(error);
  const code = "code" in error && typeof error.code === "string" ? error.code : "";
  return WORDS[code] ?? error.message;
}
