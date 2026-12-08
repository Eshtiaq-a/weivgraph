import { DesignSystemShowcase } from "@/features/design-system/design-system-showcase";
import { ModalLayer } from "@/components/layout/modal-layer";
import { NotificationLayer } from "@/components/layout/notification-layer";
import { ThemeProvider } from "@/components/theme/theme-provider";
import { AppErrorBoundary } from "@/app/error-boundary";

export default function App() {
  return (
    <ThemeProvider>
      <AppErrorBoundary>
        <ModalLayer>
          <DesignSystemShowcase />
        </ModalLayer>
        <NotificationLayer />
      </AppErrorBoundary>
    </ThemeProvider>
  );
}
