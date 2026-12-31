// What this device is, and what others show it as.

import { platform } from "nsh";

const SYSTEMS: Record<string, string> = {
  android: "Android",
  ios: "iOS",
  linux: "Linux",
  macos: "macOS",
  windows: "Windows",
};

export const DEVICE_NAME = `Sample client on ${SYSTEMS[platform.os] ?? platform.os}`;

/** Whether the system draws a page's header, and stops the app soon after it leaves the screen. */
export const ON_PHONE = platform.os === "ios" || platform.os === "android";
