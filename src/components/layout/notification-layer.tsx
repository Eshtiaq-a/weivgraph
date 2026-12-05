import { Toaster } from "@/components/ui/toast";

/** Global toast / notification host. */
export function NotificationLayer() {
  return <Toaster position="bottom-right" richColors closeButton />;
}
