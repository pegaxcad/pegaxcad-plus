/** Proje şablonu ve standart paketleri: kitaplık, projeden paket, projeye uygulama. */
import { useEffect, useState } from "react";
import { formatCount, t } from "../i18n";
import { confirmAct, errorText, fileName, packageFolder, packageJob, pickPackage, pickPackagePath, type Applied, type Modules, type Package, type PackageRow, type PackageStamp, type TemplateGroup } from "./api";
import { Dialog } from "./Dialog";
import { READY_NOTE, READY } from "./LayerDialogs";

export const packageName = (name: string) => (READY[name] ? t(READY[name]) : name);
export const packageNote = (p: Package) => (p.description === READY_NOTE ? t("stdReadyNote") : p.description);
const KINDS = ["layers", "styles", "blocks", "queries", "sheets", "settings"] as const;
const appliedText = (a: Applied) => KINDS.filter((k) => a[k]).map((k) => t(`applied_${k}`, formatCount(a[k]))).join(" · ") || t("packageNothing");

/** Projenin kurulduğu paketin kitaplıktaki yeni sürümü. */
export const newerPackage = (list: readonly PackageRow[], stamp: PackageStamp | undefined) => stamp && list.find((r) => r.package.name === stamp.name && r.package.version > stamp.version)?.package;

export function PackageDialog({ modules, crs, onApply, onClose }: {
  modules: Modules; /** projenin sistemi */ crs: number;
  onApply(p: Package, replace: boolean): Promise<Applied>; onClose(): void;
}) {
  const [list, setList] = useState<PackageRow[]>([]);
  const [at, setAt] = useState("");
  const [name, setName] = useState("");
  const [group, setGroup] = useState<TemplateGroup>("company");
  const [replace, setReplace] = useState(false);
  const [plan, setPlan] = useState<Applied | null>(null);
  const [note, setNote] = useState<{ text: string; bad?: boolean } | null>(null);
  const [busy, setBusy] = useState(false);
  const load = async () => setList(await packageJob<PackageRow[]>({ do: "list", folder: await packageFolder() }));
  const act = (f: () => Promise<string | null>) => {
    setBusy(true);
    setNote(null);
    f().then((text) => text && setNote({ text }), (e) => setNote({ text: errorText(e), bad: true })).finally(() => setBusy(false));
  };
  useEffect(() => void act(async () => (await load(), null)), []);
  const key = (r: PackageRow) => `${r.group}/${r.package.name}`;
  const row = list.find((r) => key(r) === at) ?? null;
  // uygulanmadan önce ne değişeceği denenir
  useEffect(() => {
    let live = true;
    setPlan(null);
    if (row) void packageJob<{ applied: Applied }>({ do: "apply", package: row.package, modules, replace, attempt: true }).then((r) => live && setPlan(r.applied), (e) => live && setNote({ text: errorText(e), bad: true }));
    return () => void (live = false);
  }, [row, replace, modules]);
  const stamp = modules.package;
  const newer = newerPackage(list, stamp);
  return (
    <Dialog title={t("packages").replace(/…$/, "")} onClose={onClose} wide>
      <div className="packages">
        {stamp && <p className="stamp" data-version={stamp.version}>{t("packageOf", packageName(stamp.name), String(stamp.version))}{newer && <> <button disabled={busy} onClick={() => act(async () => t("packageApplied", packageName(newer.name), appliedText(await onApply(newer, true))))}>{t("packageUpdate", String(newer.version))}</button></>}</p>}
        <div className="packlist scroll" role="listbox" aria-label={t("packageLibrary")}>
          {list.map((r) => (
            <button key={key(r)} role="option" aria-selected={key(r) === at} onClick={() => setAt(key(r))}><strong>{packageName(r.package.name)}</strong><small>{t(`stdGroup_${r.group}`)} · {t("packageVersion", String(r.package.version))}</small></button>
          ))}
        </div>
        {row && (
          <div className="packdetail">
            {packageNote(row.package) && <p className="muted">{packageNote(row.package)}</p>}
            <label className="check"><input type="checkbox" checked={replace} onChange={(e) => setReplace(e.target.checked)} />{t("packageReplace")}</label>
            <p role="status">{plan ? `${t("packagePlan")}: ${appliedText(plan)}` : "…"}</p>
            <div className="row">
              <button className="primary" disabled={busy || !plan} onClick={() => act(async () => t("packageApplied", packageName(row.package.name), appliedText(await onApply(row.package, replace))))}>{t("packageApply")}</button>
              <button disabled={busy} onClick={() => act(async () => {
                const path = await pickPackagePath(row.package.name);
                if (!path) return null;
                await packageJob({ do: "write", path, package: row.package });
                return t("saved", fileName(path));
              })}>{t("packageWrite")}</button>
              {row.group !== "ready" && <button disabled={busy} onClick={() => act(async () => {
                if (!(await confirmAct(t("packages"), t("packageRemoveText", row.package.name)))) return null;
                await packageJob({ do: "remove", folder: await packageFolder(), group: row.group as TemplateGroup, name: row.package.name });
                setAt("");
                await load();
                return null;
              })}>{t("editDelete")}</button>}
            </div>
          </div>
        )}
        <form className="row" onSubmit={(e) => {
          e.preventDefault();
          act(async () => {
            const own = name.trim();
            const made = await packageJob<Package>({ do: "extract", name: own, modules });
            const section = modules.plot?.template;
            const p: Package = { ...made, crs, ...(section && { section }) };
            // aynı adlı paketin yeni sürümü olur
            const old = list.find((r) => r.group === group && r.package.name === own);
            if (old && !(await confirmAct(t("packages"), t("packageOverText", own)))) return null;
            const version = await packageJob<number>({ do: "store", folder: await packageFolder(), group, package: p, was: old ? [group, own] : null });
            await load();
            setAt(`${group}/${own}`);
            return t("packageStored", own, String(version));
          });
        }}>
          <input aria-label={t("packageName")} placeholder={t("packageName")} value={name} onChange={(e) => setName(e.target.value)} />
          <select aria-label={t("tplLibrary")} value={group} onChange={(e) => setGroup(e.target.value as TemplateGroup)}><option value="company">{t("stdGroup_company")}</option><option value="client">{t("stdGroup_client")}</option></select>
          <button disabled={busy || !name.trim()}>{t("packageExtract")}</button>
          <button type="button" disabled={busy} onClick={() => act(async () => {
            const path = await pickPackage();
            if (!path) return null;
            const p = await packageJob<Package>({ do: "read", path });
            const old = list.find((r) => r.group === group && r.package.name === p.name);
            if (old && !(await confirmAct(t("packages"), t("packageOverText", p.name)))) return null;
            await packageJob({ do: "store", folder: await packageFolder(), group, package: p, was: old ? [group, p.name] : null });
            await load();
            setAt(`${group}/${p.name}`);
            return null;
          })}>{t("packageRead")}</button>
        </form>
        {note && <p className={note.bad ? "warn" : "good"} role={note.bad ? "alert" : "status"}>{note.text}</p>}
      </div>
    </Dialog>
  );
}
