// One joined host: whether it can be reached, a message to send, the last answer, and a way to forget the host.

import { signal, Text, View } from "nsh";
import type { JoinedHost } from "xshell-link";

import { forget, send } from "./connection";
import { Action, Field } from "./controls";
import { presenceInWords } from "./presence";

export function HostCard(props: { host: JoinedHost }) {
  const draft = signal("hello");
  const answer = signal("");
  const sending = signal(false);
  const canSend = () => !sending() && draft().trim() !== "";
  const submit = async () => {
    if (!canSend()) return;
    sending.set(true);
    answer.set("");
    answer.set(await send(props.host, draft()));
    sending.set(false);
  };
  return (
    <View testID="host" class="gap-3 rounded-(--radius) border border-border bg-card p-4">
      <View class="flex-row items-center justify-between gap-2">
        <View class="flex-1">
          <Text class="text-card-foreground">{props.host.name}</Text>
          <Text testID="presence" class="text-sm text-muted-foreground">
            {presenceInWords(props.host.presence)}
          </Text>
        </View>
        <Action label="Forget" quiet onPress={() => void forget(props.host)} />
      </View>
      <View class="flex-row items-center gap-2">
        <Field
          value={draft()}
          placeholder="Message"
          onChange={(value) => draft.set(value)}
          onSubmit={() => void submit()}
        />
        <Action label={sending() ? "Sending…" : "Send"} disabled={!canSend()} onPress={() => void submit()} />
      </View>
      <If when={answer() !== ""}>
        <Text testID="answer" accessibilityLiveRegion="polite" class="text-card-foreground">
          {answer()}
        </Text>
      </If>
    </View>
  );
}
