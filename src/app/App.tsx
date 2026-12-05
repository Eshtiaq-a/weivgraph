import { AppShell } from "@/components/layout/app-shell";
import { FoundationStatus } from "@/features/foundation/foundation-status";

export default function App() {
  return (
    <AppShell>
      <FoundationStatus />
    </AppShell>
  );
}
