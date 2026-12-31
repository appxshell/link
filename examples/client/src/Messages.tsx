// What the sample does with one joined host: a message to send, the last answer, and a count that comes in number by
// number, and the devices it trusts.

import { cleanup, signal, View } from "nsh";
import { t } from "nsh/i18n";
import type { JoinedHost } from "xshell-link";
import { Button, Card, Field, FieldLabel, Input, Text } from "xshell-ui";

import { type Count, count, send } from "./connection";
import { HostDevices } from "./HostDevices";
import { LinkStatus } from "./LinkStatus";

export function Messages(props: { host: JoinedHost }) {
  const draft = signal("hello");
  const answer = signal("");
  const sending = signal(false);
  const submit = async () => {
    if (sending() || draft().trim() === "") return;
    sending.set(true);
    answer.set("");
    answer.set(await send(props.host, draft()));
    sending.set(false);
  };
  const counted = signal("");
  const counting = signal<Count | null>(null);
  const toggle = async () => {
    const running = counting();
    if (running) return running.stop();
    counted.set("");
    const started = count(props.host, (number) => counted.set(number));
    counting.set(started);
    const why = await started.ended;
    if (why !== "") counted.set(why);
    counting.set(null);
  };
  cleanup(() => counting()?.stop());
  return (
    <Card class="gap-3 p-(--space-container)">
      <View class="flex-row flex-wrap items-center justify-between gap-2">
        <Text role="title" headingLevel={2}>
          {props.host.name}
        </Text>
        <LinkStatus testID="status" presence={props.host.presence} />
      </View>
      <Field>
        <FieldLabel>{t("message")}</FieldLabel>
        <View class="flex-row items-center gap-2">
          <Input
            class="flex-1"
            value={draft()}
            onChange={({ value }) => draft.set(value)}
            onSubmit={() => void submit()}
          />
          <Button label={t("send")} busy={sending()} disabled={draft().trim() === ""} onPress={() => void submit()} />
        </View>
      </Field>
      <If when={answer() !== ""}>
        <View accessibilityLiveRegion="polite">
          <Text testID="answer">{answer()}</Text>
        </View>
      </If>
      <View class="flex-row items-center gap-2">
        <Button label={counting() ? t("stop_counting") : t("count")} onPress={() => void toggle()} />
        <Text testID="count" tabular class="flex-1">
          {counted()}
        </Text>
      </View>
      <HostDevices host={props.host} />
    </Card>
  );
}
