// What other devices show this one as.

import { platform } from "nsh";

const SYSTEMS: Record<string, string> = {
  android: "Android",
  ios: "iOS",
  linux: "Linux",
  macos: "macOS",
  windows: "Windows",
};

export const DEVICE_NAME = `Sample client on ${SYSTEMS[platform.os] ?? platform.os}`;
