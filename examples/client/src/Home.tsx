// The one screen: a field for a pairing link, what came of it, and the joined hosts.

import { Scroll, signal, Text, View } from "nsh";

import { hosts, isJoining, isRunning, join, latestNews } from "./connection";
import { Action, Field } from "./controls";
import { HostCard } from "./HostCard";

export function Home() {
  const link = signal("");
  const canJoin = () => isRunning() && !isJoining() && link().trim() !== "";
  const submit = () => {
    if (!canJoin()) return;
    void join(link());
    link.set("");
  };
  return (
    <Scroll class="flex-1 bg-background">
      <View class="w-full max-w-xl self-center gap-6 p-4 pt-[calc(env(safe-area-inset-top)+1rem)] pb-[calc(env(safe-area-inset-bottom)+1rem)]">
        <View class="gap-2">
          <Text role="header" class="text-2xl font-semibold text-foreground">
            Join a computer
          </Text>
          <Text class="text-muted-foreground">
            Scan the code it shows with this device's camera, or paste its link here.
          </Text>
          <View class="flex-row items-center gap-2">
            <Field value={link()} placeholder="Pairing link" onChange={(value) => link.set(value)} onSubmit={submit} />
            <Action label={isJoining() ? "Joining…" : "Join"} disabled={!canJoin()} onPress={submit} />
          </View>
          <If when={latestNews() !== ""}>
            <Text testID="news" accessibilityLiveRegion="polite" class="text-foreground">
              {latestNews()}
            </Text>
          </If>
        </View>
        <View class="gap-3">
          <Text role="header" class="text-lg font-semibold text-foreground">
            Joined computers
          </Text>
          <If when={hosts().length === 0}>
            <Text class="text-muted-foreground">None yet</Text>
          </If>
          <Each of={hosts()} key={(host) => host.id}>
            {(host) => <HostCard host={host()} />}
          </Each>
        </View>
      </View>
    </Scroll>
  );
}
