import { GraphWorkspace } from "@/features/views/graph";
import { ModalLayer } from "@/components/layout/modal-layer";
import { NotificationLayer } from "@/components/layout/notification-layer";
import { ThemeProvider } from "@/components/theme/theme-provider";
import { AppErrorBoundary } from "@/app/error-boundary";

export default function App() {
  return (
    <ThemeProvider>
      <AppErrorBoundary>
        <ModalLayer>
          <GraphWorkspace />
        </ModalLayer>
        <NotificationLayer />
      </AppErrorBoundary>
    </ThemeProvider>
  );
}
