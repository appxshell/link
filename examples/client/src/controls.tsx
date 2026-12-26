// The app's look for the few controls it has, over nsh/base and the theme's tokens.

import { type JSX, Text } from "nsh";
import { Button, Input } from "nsh/base";

export function Action(props: { label: string; quiet?: boolean; disabled?: boolean; onPress: () => void }) {
  return (
    <Button
      disabled={props.disabled ?? false}
      onPress={props.onPress}
      class={`min-h-11 justify-center rounded-(--radius) px-4 transition active:opacity-60 disabled:opacity-40 ${
        props.quiet ? "" : "bg-primary"
      }`}
    >
      <Text class={props.quiet ? "text-muted-foreground" : "text-primary-foreground"}>{props.label}</Text>
    </Button>
  );
}

export function Field(props: {
  value: string;
  placeholder: string;
  disabled?: boolean;
  onChange: (value: string) => void;
  onSubmit: () => void;
}): JSX.Element {
  return (
    <Input
      value={props.value}
      placeholder={props.placeholder}
      accessibilityLabel={props.placeholder}
      readonly={props.disabled ?? false}
      autoCapitalize="none"
      autoCorrect={false}
      onChange={({ value }) => props.onChange(value)}
      onSubmit={props.onSubmit}
      class="min-h-11 flex-1 rounded-(--radius) border border-input px-3 text-foreground placeholder:text-muted-foreground"
    />
  );
}
