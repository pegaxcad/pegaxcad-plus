/** Arayüz düzenleyicisi: şerit sekmeleri, hızlı erişim, sağ tık menüleri, çift tık. Her yerden aynı komut kaydı seçilir. */
import { useState } from "react";
import { t, type MessageKey } from "../i18n";
import { search, type Command } from "./commands";
import { custom, DOUBLE_KINDS, isCustom, ordered, resetCustom, setCustom, useCustom, type CustomTab, type MenuKind } from "./custom";
import { Dialog } from "./Dialog";
import type { RibbonTab } from "./Ribbon";

/** Aranıp seçilen komut. */
function Pick({ commands, label, onPick }: { commands: readonly Command[]; label: string; onPick(id: string): void }) {
  const [query, setQuery] = useState("");
  const list = query.trim() ? search(commands, query).slice(0, 8) : [];
  return (
    <div className="pickcommand">
      <input aria-label={label} placeholder={label} value={query} onChange={(e) => setQuery(e.target.value)} />
      {list.length > 0 && <div role="listbox" aria-label={label}>{list.map((c) => <button key={c.id} role="option" aria-selected={false} data-command={c.id} onClick={() => (onPick(c.id), setQuery(""))}>{c.title}</button>)}</div>}
    </div>
  );
}
const swap = <T,>(l: readonly T[], i: number, j: number): T[] => (j < 0 || j >= l.length ? [...l] : l.with(i, l[j]).with(j, l[i]));

/** Komut listesi: sırası değişir, çıkarılır, eklenir. */
function Items({ ids, commands, label, onChange }: { ids: readonly string[]; commands: readonly Command[]; label: string; onChange(l: string[]): void }) {
  const name = (id: string) => commands.find((c) => c.id === id)?.title ?? id;
  return (
    <>
      <ul className="customitems" aria-label={label}>
        {ids.map((id, i) => <li key={id} data-id={id}><span>{name(id)}</span><button aria-label={t("orderUp", name(id))} disabled={!i} onClick={() => onChange(swap(ids, i, i - 1))}>↑</button><button aria-label={t("orderDown", name(id))} disabled={i === ids.length - 1} onClick={() => onChange(swap(ids, i, i + 1))}>↓</button><button aria-label={t("customRemove", name(id))} onClick={() => onChange(ids.filter((o) => o !== id))}>×</button></li>)}
      </ul>
      <Pick commands={commands} label={t("customAdd", label)} onPick={(id) => ids.includes(id) || onChange([...ids, id])} />
    </>
  );
}

const PARTS = ["ribbon", "quick", "menu", "double"] as const;
export function CustomDialog({ commands, tabs, onKeys, onClose }: { commands: readonly Command[]; /** programın kendi sekmeleri */ tabs: readonly RibbonTab[]; onKeys(): void; onClose(): void }) {
  const c = useCustom();
  const [part, setPart] = useState<(typeof PARTS)[number]>("ribbon");
  const [at, setAt] = useState("");
  const [name, setName] = useState("");
  const [menu, setMenu] = useState<MenuKind>("empty");
  const own = c.tabs.filter((k) => !tabs.some((b) => b.id === k.id));
  const all = ordered([...tabs.filter((k) => !k.context).map((k) => ({ id: k.id, title: k.title })), ...own], c.order);
  const base = tabs.find((k) => k.id === at);
  const open: CustomTab | undefined = c.tabs.find((k) => k.id === at) ?? (base && { id: base.id, title: "", groups: base.groups.map((g) => ({ title: g.title, items: g.items.map((i) => i.id) })) });
  /** Hazır sekme ilk değişiklikte kopyalanır. */
  const put = (k: CustomTab) => setCustom({ tabs: [...custom().tabs.filter((o) => o.id !== k.id), k] });
  const change = (menuOf: MenuKind, v: Partial<(typeof c.menus)[MenuKind]>) => setCustom({ menus: { ...custom().menus, [menuOf]: { ...custom().menus[menuOf], ...v } } });
  return (
    <Dialog title={t("customize").replace(/…$/, "")} onClose={onClose} wide>
      <div className="customize">
        <div className="row" role="tablist" aria-label={t("customize")}>
          {PARTS.map((p) => <button key={p} role="tab" aria-selected={p === part} onClick={() => setPart(p)}>{t(`custom_${p}`)}</button>)}
          <button onClick={onKeys}>{t("helpShortcuts")}</button>
          <button className="reset" disabled={!isCustom()} onClick={() => (resetCustom(), setAt(""))}>{t("customReset")}</button>
        </div>
        {part === "ribbon" && (
          <div className="customribbon">
            <div>
              <ul className="customitems" aria-label={t("ribbonTabs")}>
                {all.map((k, i) => (
                  <li key={k.id} data-id={k.id} aria-current={k.id === at || undefined}>
                    <input type="checkbox" aria-label={t("customShow", k.title)} disabled={k.id === "home"} checked={!c.hidden.includes(k.id)} onChange={(e) => setCustom({ hidden: e.target.checked ? c.hidden.filter((h) => h !== k.id) : [...c.hidden, k.id] })} />
                    <button className="name" disabled={k.id === "home"} onClick={() => setAt(k.id)}>{k.title}</button>
                    <button aria-label={t("orderUp", k.title)} disabled={!i} onClick={() => setCustom({ order: swap(all, i, i - 1).map((o) => o.id) })}>↑</button>
                    <button aria-label={t("orderDown", k.title)} disabled={i === all.length - 1} onClick={() => setCustom({ order: swap(all, i, i + 1).map((o) => o.id) })}>↓</button>
                    {own.some((o) => o.id === k.id) && <button aria-label={t("customRemove", k.title)} onClick={() => (setCustom({ tabs: c.tabs.filter((o) => o.id !== k.id) }), setAt(""))}>×</button>}
                  </li>
                ))}
              </ul>
              <form className="row" onSubmit={(e) => {
                e.preventDefault();
                const title = name.trim();
                if (!title) return;
                const id = `own:${title}`;
                if (!c.tabs.some((k) => k.id === id)) put({ id, title, groups: [{ title, items: [] }] });
                setAt(id);
                setName("");
              }}><input aria-label={t("customTabName")} placeholder={t("customTabName")} value={name} onChange={(e) => setName(e.target.value)} /><button disabled={!name.trim()}>{t("customTabAdd")}</button></form>
            </div>
            <div>
              {!open && <p className="hint">{t("customTabHint")}</p>}
              {open?.groups.map((g, i) => (
                <section key={i}>
                  <input aria-label={t("customGroup")} value={g.title} onChange={(e) => put({ ...open, groups: open.groups.with(i, { ...g, title: e.target.value }) })} />
                  <Items ids={g.items} commands={commands} label={g.title || t("customGroup")} onChange={(items) => put({ ...open, groups: open.groups.with(i, { ...g, items }) })} />
                </section>
              ))}
              {open && <div className="row">
                <button onClick={() => put({ ...open, groups: [...open.groups, { title: t("customGroup"), items: [] }] })}>{t("customGroupAdd")}</button>
                {base && c.tabs.some((k) => k.id === at) && <button onClick={() => setCustom({ tabs: c.tabs.filter((k) => k.id !== at) })}>{t("customTabReset")}</button>}
              </div>}
            </div>
          </div>
        )}
        {part === "quick" && <><p className="hint">{t("customQuickHint")}</p><Items ids={c.quick} commands={commands} label={t("custom_quick")} onChange={(quick) => setCustom({ quick })} /></>}
        {part === "menu" && (
          <>
            <select aria-label={t("custom_menu")} value={menu} onChange={(e) => setMenu(e.target.value as MenuKind)}><option value="empty">{t("menuEmpty")}</option><option value="selection">{t("menuSelection")}</option></select>
            <h2 className="sec">{t("customMenuAdded")}</h2>
            <Items ids={c.menus[menu].add} commands={commands} label={t("customMenuAdded")} onChange={(add) => change(menu, { add })} />
            <h2 className="sec">{t("customMenuHidden")}</h2>
            <Items ids={c.menus[menu].hide} commands={commands} label={t("customMenuHidden")} onChange={(hide) => change(menu, { hide })} />
          </>
        )}
        {part === "double" && (
          <>
            <p className="hint">{t("customDoubleHint")}</p>
            <ul className="customitems" aria-label={t("custom_double")}>
              {DOUBLE_KINDS.map((k) => {
                const title = k ? t(`kind_${k}` as MessageKey) : t("customDoubleEmpty");
                const id = c.double[k];
                return (
                  <li key={k} data-id={k}>
                    <span>{title}</span><em>{id ? (commands.find((o) => o.id === id)?.title ?? id) : t("customDoubleOwn")}</em>
                    {id ? <button aria-label={t("customRemove", title)} onClick={() => setCustom({ double: Object.fromEntries(Object.entries(c.double).filter(([o]) => o !== k)) })}>×</button> : <Pick commands={commands} label={t("customAdd", title)} onPick={(to) => setCustom({ double: { ...c.double, [k]: to } })} />}
                  </li>
                );
              })}
            </ul>
          </>
        )}
      </div>
    </Dialog>
  );
}
