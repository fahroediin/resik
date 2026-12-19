export type ThemeSetting = "system" | "light" | "dark";

export function resolveTheme(setting: ThemeSetting, systemDark: boolean): "light" | "dark" {
  if (setting !== "system") return setting;
  return systemDark ? "dark" : "light";
}

/** Apply now and follow the system while the setting says so. Returns the clean-up. */
export function applyTheme(setting: ThemeSetting): () => void {
  const query = window.matchMedia("(prefers-color-scheme: dark)");
  const apply = () => {
    document.documentElement.dataset.theme = resolveTheme(setting, query.matches);
  };
  apply();
  query.addEventListener("change", apply);
  return () => query.removeEventListener("change", apply);
}
