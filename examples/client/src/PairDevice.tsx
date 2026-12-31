// A field for a host's pairing link or short code, and the question before this device joins it.

import { cleanup, platform, signal, View } from "nsh";
import { t } from "nsh/i18n";
import { type JoinedHost, Link } from "xshell-link";
import { Button, Field, FieldDescription, FieldError, FieldLabel, Input } from "xshell-ui";

import { type By, inWords } from "./failures";
import { askToJoin, askToJoinFound, JoinQuestion } from "./JoinQuestion";

/** Only digits, and what people put between them. A pairing link always has a letter. */
const LIKE_A_CODE = /^[\d\s-]+$/;

export function PairDevice(props: { onJoined: (host: JoinedHost) => void }) {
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
    if (LIKE_A_CODE.test(text)) return void find(text);
    try {
      askToJoin(text, asker);
    } catch (error) {
      refused.set({ error, by: "link" });
    }
  };
  const failure = () => {
    const why = refused();
    return why === null ? undefined : inWords(why.error, why.by);
  };
  return (
    <View>
      <Field>
        <FieldLabel>{t("pair.label")}</FieldLabel>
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
            label={t("pair.join")}
            busy={finding()}
            disabled={entered().trim() === ""}
            onPress={submit}
          />
        </View>
        <FieldDescription>{onPhone ? t("pair.scan_or_enter") : t("pair.enter")}</FieldDescription>
        <FieldError>{failure()}</FieldError>
      </Field>
      <JoinQuestion
        asker={asker}
        onJoined={(host) => {
          entered.set("");
          props.onJoined(host);
        }}
      />
    </View>
  );
}
