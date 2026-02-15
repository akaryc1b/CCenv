/// Extract a human-readable error message from an unknown thrown value.
/// Handles both Tauri CommandError objects and native Error instances.
export function extractErrorMessage(e: unknown): string {
  if (typeof e === "object" && e !== null) {
    // Tauri CommandError: { message: string, code: string }
    if ("message" in e && typeof (e as { message: unknown }).message === "string") {
      return (e as { message: string }).message;
    }
  }
  if (e instanceof Error) return e.message;
  return String(e);
}
