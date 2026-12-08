import { AppErrorBoundary } from "@/app/error-boundary";
import { WeivGraphApp } from "@/features/app/weivgraph-app";

export default function App() {
  return (
    <AppErrorBoundary>
      <WeivGraphApp />
    </AppErrorBoundary>
  );
}
