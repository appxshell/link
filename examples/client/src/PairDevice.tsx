// Pairing this device with a computer, by the code the computer shows: scanned, or pasted where there is no camera.

import { signal, View } from "nsh";
import { t } from "nsh/i18n";
import { type JoinedHost, Link } from "xshell-link";
import { Button, Field, FieldDescription, FieldError, FieldLabel, Input } from "xshell-ui";

import { CodeScanner } from "./CodeScanner";
import { inWords } from "./failures";

export function PairDevice(props: { onPaired: (host: JoinedHost) => void }) {
  const entered = signal("");
  const scanning = signal(false);
  const pairing = signal(false);
  const failure = signal("");

  const pair = async () => {
    const code = entered().trim();
    if (code === "" || pairing()) return;
    failure.set("");
    pairing.set(true);
    try {
      const host = await Link.pair(code);
      entered.set("");
      props.onPaired(host);
    } catch (error) {
      // The code stays, for another try.
      failure.set(inWords(error));
    }
    pairing.set(false);
  };
  const enter = (code: string) => {
    failure.set("");
    entered.set(code);
  };
  return (
    <View class="gap-3">
      <If
        when={scanning()}
        else={
          <Button
            variant="primary"
            label={t("pair.scan")}
            disabled={pairing()}
            onPress={() => {
              enter("");
              scanning.set(true);
            }}
          />
        }
      >
        <CodeScanner
          onCancel={() => scanning.set(false)}
          onScanned={(code) => {
            scanning.set(false);
            enter(code);
            void pair();
          }}
        />
      </If>
      <Field>
        <FieldLabel>{t("pair.code")}</FieldLabel>
        <View class="flex-row items-center gap-2">
          <Input
            class="flex-1"
            value={entered()}
            clearable
            disabled={pairing()}
            autoCapitalize="none"
            autoCorrect={false}
            returnKeyType="go"
            submitBehavior="submit"
            onChange={({ value }) => enter(value)}
            onSubmit={() => void pair()}
          />
          <Button
            label={t("pair.pair")}
            busy={pairing()}
            disabled={entered().trim() === ""}
            onPress={() => void pair()}
          />
        </View>
        <FieldDescription>{t("pair.paste")}</FieldDescription>
        <FieldError>{failure() || undefined}</FieldError>
      </Field>
    </View>
  );
}
