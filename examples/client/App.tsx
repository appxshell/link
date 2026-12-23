// The sample client: the smallest NSH app on xshell-link. What it will do is the first milestone,
// docs/specs/2026-12-22-first-connection.md.

import { mount, Text, View } from "nsh";
import { Link } from "xshell-link";

function App() {
  return (
    <View class="flex-1 items-center justify-center p-6 bg-background">
      <Text class="text-foreground">{Link ? "xshell-link is linked" : "xshell-link is missing"}</Text>
    </View>
  );
}

mount(() => <App />);
