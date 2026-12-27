// PairDevice: a field for a host's pairing link, and the question before this device joins it.

import { platform, signal, View } from "nsh";
import type { JoinedHost } from "xshell-link";
import { Button, Field, TextField } from "xshell-ui";

import { failureInWords, words } from "../words";
import { askToJoin, JoinQuestion } from "./question";

export type PairDeviceProps = {
  /** Whether to offer scanning too, on a phone: for an app that opens for pairing links, which `PairingLinks` takes. */
  scan?: boolean;
  /** Runs once this device has joined a host with a link from the field. */
  onJoined?: (host: JoinedHost) => void;
  class?: string;
  testID?: string;
};

export function PairDevice(props: PairDeviceProps) {
  // A computer's camera opens no links.
  const onPhone = platform.os === "ios" || platform.os === "android";
  const asker = Symbol("PairDevice");
  const link = signal("");
  const refused = signal<unknown>(null);
  const submit = () => {
    if (link().trim() === "") return;
    try {
      askToJoin(link(), asker);
    } catch (error) {
      refused.set(error);
    }
  };
  return (
    <View class={props.class} testID={props.testID}>
      <Field
        label={words().pairingLink}
        description={props.scan && onPhone ? words().scanOrPasteLink : words().pasteLink}
        error={refused() === null ? undefined : failureInWords(refused())}
      >
        <View class="flex-row items-center gap-2">
          <TextField
            class="flex-1"
            value={link()}
            clearable
            autoCapitalize="none"
            autoCorrect={false}
            returnKeyType="go"
            submitBehavior="submit"
            onChange={({ value }) => {
              refused.set(null);
              link.set(value);
            }}
            onSubmit={submit}
          />
          <Button variant="primary" label={words().join} disabled={link().trim() === ""} onPress={submit} />
        </View>
      </Field>
      <JoinQuestion
        asker={asker}
        onJoined={(host) => {
          link.set("");
          props.onJoined?.(host);
        }}
      />
    </View>
  );
}
