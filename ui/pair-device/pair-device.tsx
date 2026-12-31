// PairDevice: a field for a host's pairing link or short code, and the question before this device joins it.

import { cleanup, platform, signal, View } from "nsh";
import { type JoinedHost, Link } from "xshell-link";
import { Button, Field, FieldDescription, FieldError, FieldLabel, Input } from "xshell-ui";

import { type By, failureInWords, words } from "../words";
import { askToJoin, askToJoinFound, JoinQuestion } from "./question";

export type PairDeviceProps = {
  /** Whether to offer scanning too, on a phone: for an app that opens for pairing links, which `PairingLinks` takes. */
  scan?: boolean;
  /** Whether the field takes a short code too: for an app that gives `Link.start` a discovery service. */
  code?: boolean;
  /** Runs once this device has joined a host with a link or a code from the field. */
  onJoined?: (host: JoinedHost) => void;
  class?: string;
  testID?: string;
};

/** Only digits, and what people put between them. A pairing link always has a letter. */
const LIKE_A_CODE = /^[\d\s-]+$/;

export function PairDevice(props: PairDeviceProps) {
  // A computer's camera opens no links.
  const onPhone = platform.os === "ios" || platform.os === "android";
  const asker = Symbol("PairDevice");
  const entered = signal("");
  const finding = signal(false);
  const refused = signal<{ error: unknown; by: By } | null>(null);
  let gone = false;
  cleanup(() => {
    gone = true;
  });

  const find = async (code: string) => {
    finding.set(true);
    try {
      const found = await Link.find(code);
      if (gone) found.leave();
      else askToJoinFound(found, asker);
    } catch (error) {
      refused.set({ error, by: "code" });
    }
    finding.set(false);
  };
  const submit = () => {
    const text = entered().trim();
    if (text === "" || finding()) return;
    refused.set(null);
    if (props.code && LIKE_A_CODE.test(text)) return void find(text);
    try {
      askToJoin(text, asker);
    } catch (error) {
      refused.set({ error, by: "link" });
    }
  };
  const description = () => {
    const { enter, scanOrEnter } = props.code ? words().linkOrCode : words().link;
    return props.scan && onPhone ? scanOrEnter : enter;
  };
  const failure = () => {
    const why = refused();
    return why === null ? undefined : failureInWords(why.error, why.by);
  };
  return (
    <View class={props.class} testID={props.testID}>
      <Field>
        <FieldLabel>{props.code ? words().linkOrCode.label : words().link.label}</FieldLabel>
        <View class="flex-row items-center gap-2">
          <Input
            class="flex-1"
            value={entered()}
            clearable
            disabled={finding()}
            autoCapitalize="none"
            autoCorrect={false}
            returnKeyType="go"
            submitBehavior="submit"
            onChange={({ value }) => {
              refused.set(null);
              entered.set(value);
            }}
            onSubmit={submit}
          />
          <Button
            variant="primary"
            label={words().join}
            busy={finding()}
            disabled={entered().trim() === ""}
            onPress={submit}
          />
        </View>
        <FieldDescription>{description()}</FieldDescription>
        <FieldError>{failure()}</FieldError>
      </Field>
      <JoinQuestion
        asker={asker}
        onJoined={(host) => {
          entered.set("");
          props.onJoined?.(host);
        }}
      />
    </View>
  );
}
