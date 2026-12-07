export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function isWebDemoMode(): boolean {
  return !isTauriRuntime();
}
