// What the connection UI says, in the languages ui.xshell's own words come in. Read inside a binding, `words()` follows
// the person's language.

import type { HostPresence } from "xshell-link";
import { activeLocale } from "xshell-ui";

/** How the person says which host to join. */
export type By = "link" | "code";

/** The field that takes a link, or a link and a code. */
type Entry = { label: string; enter: string; scanOrEnter: string };

type Words = {
  link: Entry;
  linkOrCode: Entry;
  join: string;
  joinThis: string;
  joinAgain: (host: string) => string;
  joinFound: (host: string) => string;
  showsThisCode: string;
  joinOnlyIfTrusted: string;
  notNow: string;
  close: string;
  tryAgain: string;
  none: string;
  forget: string;
  forgetHost: (host: string) => string;
  forgetMeans: string;
  cancel: string;
  joinWithNewLink: string;
  connecting: string;
  online: (path: "direct" | "relayed", roundTrip: number) => string;
  offline: string;
  notPaired: string;
  /** By the codes in docs/reference/link.md. */
  failures: Record<string, string>;
  /** The same after a short code, where it has to be said otherwise. */
  codeFailures: Record<string, string>;
};

const ENGLISH: Words = {
  link: {
    label: "Pairing link",
    enter: "Paste the link that the computer shows",
    scanOrEnter: "Scan the code that the computer shows with this device's camera, or paste its link here",
  },
  linkOrCode: {
    label: "Pairing link or code",
    enter: "Paste the link that the computer shows, or type its 12 digits",
    scanOrEnter:
      "Scan the QR code that the computer shows with this device's camera, or enter its link or its 12 digits here",
  },
  join: "Join",
  joinThis: "Join this computer?",
  joinAgain: (host) => `Join ${host} again?`,
  joinFound: (host) => `Join ${host}?`,
  showsThisCode: "This is the computer that shows the code you typed.",
  joinOnlyIfTrusted: "A link leads to whoever made it. Join only if you made it yourself, or trust the person who did.",
  notNow: "Not now",
  close: "Close",
  tryAgain: "Try again",
  none: "No computers joined yet",
  forget: "Forget",
  forgetHost: (host) => `Forget ${host}?`,
  forgetMeans:
    "To join it again you need a new link. The computer keeps this device on its list until you remove it there.",
  cancel: "Cancel",
  joinWithNewLink: "Join it again with a new link",
  connecting: "Connecting…",
  online: (path, roundTrip) => `Online · ${path === "direct" ? "Direct" : "Relayed"} · ${roundTrip} ms`,
  offline: "Offline",
  notPaired: "Removed this device",
  failures: {
    ERR_LINK_INVALID_LINK: "This is not a pairing link, or it comes from a newer version",
    ERR_LINK_USED: "This link has already been used. Make a new one on the computer.",
    ERR_LINK_EXPIRED: "This link has expired. Make a new one on the computer.",
    ERR_LINK_UNKNOWN_INVITATION: "The computer doesn't know this link any more. Make a new one there.",
    ERR_LINK_UNREACHABLE: "The computer can't be reached. Check that it is running and that both devices are online.",
    ERR_LINK_HOST_FAILED: "The computer couldn't save the pairing. Look at its screen, then try again.",
    ERR_LINK_NOT_UNDERSTOOD: "This app and the computer don't understand each other. Update both.",
    ERR_LINK_NOT_SAVED: "This device couldn't save the change. Free some space, then try again.",
  },
  codeFailures: {
    ERR_LINK_INVALID_CODE: "A code has 12 digits.",
    ERR_LINK_NO_DISCOVERY: "This app can't look up codes. Use the link instead.",
    ERR_LINK_DISCOVERY_UNREACHABLE: "The code can't be looked up. Check that this device is online, or use the link.",
    ERR_LINK_CODE_NOT_FOUND:
      "This code isn't valid. Check it, or make a new one on the computer. The clock of this device has to be right too.",
    ERR_LINK_WRONG_CODE: "The computer shows another code. Check it, or make a new one there if it is the same.",
    ERR_LINK_CODE_VOID: "This code was tried too often. Make a new one on the computer, or use its link.",
    ERR_LINK_USED: "This code has already been used. Make a new one on the computer.",
    ERR_LINK_EXPIRED: "This code has expired. Make a new one on the computer.",
    ERR_LINK_UNREACHABLE:
      "The computer can't be reached. Make a new code there, and check that both devices are online.",
  },
};

const SIMPLIFIED: Words = {
  link: {
    label: "配对链接",
    enter: "粘贴电脑上显示的链接",
    scanOrEnter: "用这台设备的相机扫描电脑上显示的二维码，或在这里粘贴链接",
  },
  linkOrCode: {
    label: "配对链接或短码",
    enter: "粘贴电脑上显示的链接，或输入那 12 位数字",
    scanOrEnter: "用这台设备的相机扫描电脑上显示的二维码，或在这里粘贴链接、输入那 12 位数字",
  },
  join: "加入",
  joinThis: "加入这台电脑？",
  joinAgain: (host) => `重新加入“${host}”？`,
  joinFound: (host) => `加入“${host}”？`,
  showsThisCode: "你输入的短码就是这台电脑显示的。",
  joinOnlyIfTrusted: "链接通向生成它的那台电脑。只有链接是你自己生成的，或者你信任给你链接的人，才加入。",
  notNow: "暂不加入",
  close: "关闭",
  tryAgain: "重试",
  none: "还没有加入任何电脑",
  forget: "移除",
  forgetHost: (host) => `移除“${host}”？`,
  forgetMeans: "再次加入需要新的链接。那台电脑仍会保留这台设备，直到你在那边移除它。",
  cancel: "取消",
  joinWithNewLink: "请用新链接重新加入",
  connecting: "正在连接…",
  online: (path, roundTrip) => `在线 · ${path === "direct" ? "直连" : "中继"} · ${roundTrip} 毫秒`,
  offline: "离线",
  notPaired: "已移除这台设备",
  failures: {
    ERR_LINK_INVALID_LINK: "这不是配对链接，或者来自更新的版本",
    ERR_LINK_USED: "这个链接已经用过。请在电脑上重新生成一个。",
    ERR_LINK_EXPIRED: "这个链接已过期。请在电脑上重新生成一个。",
    ERR_LINK_UNKNOWN_INVITATION: "电脑已不认识这个链接。请在电脑上重新生成一个。",
    ERR_LINK_UNREACHABLE: "连不上这台电脑。请确认它正在运行，并且两台设备都已联网。",
    ERR_LINK_HOST_FAILED: "电脑没能保存配对。请查看它的屏幕，然后重试。",
    ERR_LINK_NOT_UNDERSTOOD: "这个应用和电脑的版本对不上。请把两边都更新。",
    ERR_LINK_NOT_SAVED: "这台设备没能保存更改。请腾出一些空间，然后重试。",
  },
  codeFailures: {
    ERR_LINK_INVALID_CODE: "短码是 12 位数字。",
    ERR_LINK_NO_DISCOVERY: "这个应用查不了短码，请改用链接。",
    ERR_LINK_DISCOVERY_UNREACHABLE: "现在查不了短码。请确认这台设备已联网，或改用链接。",
    ERR_LINK_CODE_NOT_FOUND: "这个短码无效。请核对，或在电脑上重新生成一个。这台设备的时间也要准确。",
    ERR_LINK_WRONG_CODE: "电脑上显示的是另一个短码。请核对；如果一样，就在电脑上重新生成一个。",
    ERR_LINK_CODE_VOID: "这个短码试错的次数太多。请在电脑上重新生成一个，或改用链接。",
    ERR_LINK_USED: "这个短码已经用过。请在电脑上重新生成一个。",
    ERR_LINK_EXPIRED: "这个短码已过期。请在电脑上重新生成一个。",
    ERR_LINK_UNREACHABLE: "连不上这台电脑。请在电脑上重新生成一个短码，并确认两台设备都已联网。",
  },
};

const TRADITIONAL: Words = {
  link: {
    label: "配對連結",
    enter: "貼上電腦上顯示的連結",
    scanOrEnter: "用這部裝置的相機掃描電腦上顯示的 QR 碼，或在這裡貼上連結",
  },
  linkOrCode: {
    label: "配對連結或短碼",
    enter: "貼上電腦上顯示的連結，或輸入那 12 位數字",
    scanOrEnter: "用這部裝置的相機掃描電腦上顯示的 QR 碼，或在這裡貼上連結、輸入那 12 位數字",
  },
  join: "加入",
  joinThis: "加入這部電腦？",
  joinAgain: (host) => `重新加入「${host}」？`,
  joinFound: (host) => `加入「${host}」？`,
  showsThisCode: "你輸入的短碼就是這部電腦顯示的。",
  joinOnlyIfTrusted: "連結通往產生它的那部電腦。只有連結是你自己產生的，或者你信任給你連結的人，才加入。",
  notNow: "暫不加入",
  close: "關閉",
  tryAgain: "重試",
  none: "還沒有加入任何電腦",
  forget: "移除",
  forgetHost: (host) => `移除「${host}」？`,
  forgetMeans: "再次加入需要新的連結。那部電腦仍會保留這部裝置，直到你在那邊移除它。",
  cancel: "取消",
  joinWithNewLink: "請用新連結重新加入",
  connecting: "正在連線…",
  online: (path, roundTrip) => `在線 · ${path === "direct" ? "直連" : "中繼"} · ${roundTrip} 毫秒`,
  offline: "離線",
  notPaired: "已移除這部裝置",
  failures: {
    ERR_LINK_INVALID_LINK: "這不是配對連結，或者來自更新的版本",
    ERR_LINK_USED: "這個連結已經用過。請在電腦上重新產生一個。",
    ERR_LINK_EXPIRED: "這個連結已過期。請在電腦上重新產生一個。",
    ERR_LINK_UNKNOWN_INVITATION: "電腦已不認得這個連結。請在電腦上重新產生一個。",
    ERR_LINK_UNREACHABLE: "連不上這部電腦。請確認它正在執行，並且兩部裝置都已連網。",
    ERR_LINK_HOST_FAILED: "電腦沒能儲存配對。請查看它的螢幕，然後重試。",
    ERR_LINK_NOT_UNDERSTOOD: "這個應用程式和電腦的版本對不上。請把兩邊都更新。",
    ERR_LINK_NOT_SAVED: "這部裝置沒能儲存變更。請騰出一些空間，然後重試。",
  },
  codeFailures: {
    ERR_LINK_INVALID_CODE: "短碼是 12 位數字。",
    ERR_LINK_NO_DISCOVERY: "這個應用程式查不了短碼，請改用連結。",
    ERR_LINK_DISCOVERY_UNREACHABLE: "現在查不了短碼。請確認這部裝置已連網，或改用連結。",
    ERR_LINK_CODE_NOT_FOUND: "這個短碼無效。請核對，或在電腦上重新產生一個。這部裝置的時間也要準確。",
    ERR_LINK_WRONG_CODE: "電腦上顯示的是另一個短碼。請核對；如果一樣，就在電腦上重新產生一個。",
    ERR_LINK_CODE_VOID: "這個短碼試錯的次數太多。請在電腦上重新產生一個，或改用連結。",
    ERR_LINK_USED: "這個短碼已經用過。請在電腦上重新產生一個。",
    ERR_LINK_EXPIRED: "這個短碼已過期。請在電腦上重新產生一個。",
    ERR_LINK_UNREACHABLE: "連不上這部電腦。請在電腦上重新產生一個短碼，並確認兩部裝置都已連網。",
  },
};

/** The words in the person's language; English where there are none. */
export function words(): Words {
  const locale = activeLocale();
  if (!/^zh\b/i.test(locale)) return ENGLISH;
  return /\b(hant|tw|hk|mo)\b/i.test(locale) ? TRADITIONAL : SIMPLIFIED;
}

/** A host's presence, for a person to read. */
export function presenceInWords(presence: HostPresence): string {
  switch (presence.state) {
    case "connecting":
      return words().connecting;
    case "online":
      return words().online(presence.path, presence.roundTrip);
    case "offline":
      return words().offline;
    case "notPaired":
      return words().notPaired;
  }
}

/** The code of one of link's errors, or nothing. */
export function codeOf(error: unknown): string {
  return error instanceof Error && "code" in error && typeof error.code === "string" ? error.code : "";
}

/** What went wrong, for a person to read. */
export function failureInWords(error: unknown, by: By = "link"): string {
  const code = codeOf(error);
  const { failures, codeFailures } = words();
  const known = (by === "code" ? codeFailures[code] : undefined) ?? failures[code];
  return known ?? (error instanceof Error ? error.message : String(error));
}
