/** Bütün ayarlar ve profiller tek dosyada: başka bilgisayara taşınır, oradan alınır. */
const FORMAT = "PegaXCad+ ayarları";
/** Bu bilgisayara özgü olanlar taşınmaz: ekranın ölçüsü, son dosyalar, çizici, günlükteki ad. Eklenti koddur, ayar dosyasıyla sessizce kurulmaz. */
const LOCAL = ["sonDosyalar", "cizici", "eklentiler"];
const OWN: readonly string[] = ["pxmm", "who"];

export function exportSettings(): string {
  const all: Record<string, unknown> = {};
  for (let i = 0; i < localStorage.length; i++) {
    const k = localStorage.key(i)!;
    if (!LOCAL.includes(k)) all[k] = localStorage.getItem(k);
  }
  if (typeof all.ayarlar === "string") all.ayarlar = JSON.stringify(Object.fromEntries(Object.entries(JSON.parse(all.ayarlar) as object).filter(([k]) => !OWN.includes(k))));
  return JSON.stringify({ format: FORMAT, version: 1, settings: all }, null, 2);
}
/** Dosyadakileri yerine koyar; dosyada olmayan ayar varsayılanına döner. Biçim tutmazsa yanlış. */
export function importSettings(text: string): boolean {
  let v: { format?: string; version?: number; settings?: Record<string, unknown> };
  try {
    v = JSON.parse(text) as typeof v;
    if (v?.format !== FORMAT || v.version !== 1 || !v.settings || typeof v.settings !== "object" || !Object.values(v.settings).every((s) => typeof s === "string")) return false;
    // ayarların kendisi de okunabilmelidir
    if (v.settings.ayarlar !== undefined && typeof JSON.parse(v.settings.ayarlar as string) !== "object") return false;
  } catch {
    return false;
  }
  const mine = JSON.parse(localStorage.getItem("ayarlar") ?? "{}") as Record<string, unknown>;
  const kept = Object.fromEntries(OWN.filter((k) => k in mine).map((k) => [k, mine[k]]));
  for (const k of Object.keys(localStorage)) if (!LOCAL.includes(k)) localStorage.removeItem(k);
  for (const [k, s] of Object.entries(v.settings)) if (!LOCAL.includes(k)) localStorage.setItem(k, s as string);
  localStorage.setItem("ayarlar", JSON.stringify({ ...(JSON.parse(localStorage.getItem("ayarlar") ?? "{}") as object), ...kept }));
  return true;
}
