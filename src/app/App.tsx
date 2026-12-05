import { DesignSystemShowcase } from "@/features/design-system/design-system-showcase";
import { ModalLayer } from "@/components/layout/modal-layer";
import { NotificationLayer } from "@/components/layout/notification-layer";
import { ThemeProvider } from "@/components/theme/theme-provider";

export default function App() {
  return (
    <ThemeProvider>
      <ModalLayer>
        <DesignSystemShowcase />
      </ModalLayer>
      <NotificationLayer />
    </ThemeProvider>
  );
}
