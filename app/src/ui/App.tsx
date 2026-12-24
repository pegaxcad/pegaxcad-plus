import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Drawing } from "../drawing/wire";
import { formatCoord, formatCount, formatDegrees, t } from "../i18n";
import { css } from "../render/texts";
import {
  confirmDiscard, confirmRecover, crsList, errorText, drawingNotes, fileName, isProject, locate, openDrawing, pickDrawing, pickFile, pickProjectPath, pickSavePath, projectOpen, projectRestore,
  projectSave, recoveryList, recoveryOpen, recoveryRelease, savedMessage, saveDrawing, startupFile, type Crs, type Found, type Message, type TerrainSettings,
} from "./api";
import { useAutosave } from "./autosave";
import { Canvas, type CanvasHandle } from "./Canvas";
import { CrsPicker } from "./CrsPicker";
import { Recovery } from "./Recovery";
import { TerrainPanel, workOf, type TerrainHandle } from "./TerrainPanel";

/** TUREF / TM30 */
const DEFAULT_CRS = 5254;
/** Kurtarılan çalışma hiçbir kayıtlı duruma eşit değildir. */
const UNSAVED = { work: "-", state: "-" };
/** Kullanıcının son seçtiği sistem; projenin sistemi bunu değiştirmez. */
const defaultCrs = () => Number(localStorage.getItem("koordinatSistemi")) || DEFAULT_CRS;

/** Aynı dosyanın yolları: Windows'ta harf büyüklüğü ve ayraç ayırmaz. */
const pathKey = (p: string) => (/^([a-z]:|\\\\)/i.test(p) ? p.replaceAll("/", "\\").toLowerCase() : p);

export function App() {
  const [drawing, setDrawing] = useState<Drawing | null>(null);
  const [path, setPath] = useState("");
  const [visible, setVisible] = useState<boolean[]>([]);
  /** açık proje dosyası; yalnız çizim açıksa boş */
  const [project, setProject] = useState("");
  /** projeden gelen arazi çalışması */
  const [initial, setInitial] = useState<TerrainSettings | null>(null);
  /** şimdiki arazi çalışması (`TerrainPanel.onWork`) */
  const [work, setWork] = useState<string | null>("");
  /** son kaydedilen ya da açılan durum */
  const [saved, setSaved] = useState<{ work: string | null; state: string }>({ work: "", state: "" });
  /** süren işin iletisi */
  const [working, setWorking] = useState("");
  const [message, setMessage] = useState<Message | null>(null);
  const [renderer, setRenderer] = useState("");
  /** açılan çizim sayısı: her çizimde arazi paneli baştan kurulur */
  const [opened, setOpened] = useState(0);
  const [terrain, setTerrain] = useState(false);
  const [overlay, setOverlay] = useState<Drawing | null>(null);
  /** kesit grafiklerinin yeri */
  const [dock, setDock] = useState<HTMLDivElement | null>(null);
  const terrainPanel = useRef<TerrainHandle>(null);
  const canvas = useRef<CanvasHandle>(null);
  const east = useRef<HTMLOutputElement>(null);
  const north = useRef<HTMLOutputElement>(null);
  const lat = useRef<HTMLOutputElement>(null);
  const lon = useRef<HTMLOutputElement>(null);
  const geoid = useRef<HTMLOutputElement>(null);
  const outside = useRef<HTMLSpanElement>(null);
  const [systems, setSystems] = useState<Crs[]>([]);
  const [epsg, setEpsg] = useState(defaultCrs);
  const cursor = useRef({ at: null as { x: number; y: number } | null, epsg, running: false });
  const busy = useRef(false);

  const applyCrs = useCallback((epsg: number) => {
    setEpsg(epsg);
    cursor.current.epsg = epsg;
    void updatePlace();
  }, []);

  const state = JSON.stringify([epsg, visible]);
  // proje açılmadıkça katman ve sistem değişikliği sorulmaz: yalnız çizime bakan kullanıcı uyarı görmesin
  const dirty = !!drawing && (work !== saved.work || (!!project && state !== saved.state));
  const latest = useRef({ dirty, path, project, epsg, visible, terrain, work });
  latest.current = { dirty, path, project, epsg, visible, terrain, work };
  const autosave = useAutosave(
    dirty,
    work === null ? null : JSON.stringify([path, project, state, work, terrain]),
    () => ({ project: latest.current.project, work: workState() }),
    (e) => setMessage({ kind: "error", title: t("recoveryFailed"), text: errorText(e) }),
  );
  /** Kaydedilecek durum; `work` geçerliyken. */
  const workState = () => {
    const { epsg, visible, terrain, work } = latest.current;
    return { crs: epsg, visible, terrainOpen: terrain, terrain: work ? (JSON.parse(work) as TerrainSettings) : null };
  };

  /** Dosya seçtirip açar; `path` verilirse onu, `copy` verilirse kurtarma kopyasını açar. */
  const openFile = useCallback(async ({ path: given, copy }: { path?: string; copy?: Found } = {}) => {
    if (busy.current) return;
    busy.current = true;
    let name = "";
    let adopted = false;
    try {
      if (latest.current.dirty && !(await confirmDiscard())) return;
      const picked = copy ? (copy.file ?? copy.drawing) : (given ?? (await pickFile()));
      if (!picked) return;
      name = fileName(picked);
      // çöken çalışma, dosya başlangıç ekranı görülmeden açılınca da önerilir; şimdi bırakılan çalışma önerilmez
      const same = (f: Found) => pathKey(f.file ?? f.drawing) === pathKey(picked) && !(f.own && latest.current.path);
      const left = copy ? undefined : (await recoveryList().catch(() => [])).find(same);
      if (left && (await confirmRecover(name, left))) copy = left;
      setWorking(t("loading", name));
      setMessage(null);
      const recovered = copy && (await recoveryOpen(copy.id));
      adopted = !!copy;
      const found = recovered ?? (isProject(picked) ? await projectOpen(picked) : null);
      let path: string | null = picked;
      if (found) {
        path = found.drawing ?? (await pickDrawing(t("projectFind", fileName(found.wanted))));
        if (!path) return setMessage({ kind: "error", title: t("errorTitle", name), text: t("projectNoDrawing", found.wanted) });
      }
      autosave.hold();
      const d = await openDrawing(path);
      const restored = found && (await projectRestore(found.project));
      const visible = restored?.visible ?? d.layers.map((l) => l.visible);
      const crs = found?.project.crs ?? defaultCrs();
      const open = found ? found.project.terrainOpen : latest.current.terrain;
      const work = workOf(restored?.terrain ?? null);
      setOverlay(null);
      setOpened((n) => n + 1);
      setDrawing(d);
      setVisible(visible);
      setPath(path);
      setProject(recovered ? (recovered.file ?? "") : found ? picked : "");
      setInitial(restored?.terrain ?? null);
      setWork(work);
      setTerrain(open);
      applyCrs(crs);
      setSaved(copy ? UNSAVED : { work, state: JSON.stringify([crs, visible]) });
      if (copy) autosave.adopt();
      adopted = false;
      const notes = copy ? [t("recoveredText")] : [];
      if (recovered?.newer) notes.push(t("recoveredNewer"));
      if (restored?.changed) notes.push(t("projectChanged"));
      if (restored?.missing.length) notes.push(t("projectMissing", restored.missing.join(", ")));
      notes.push(...(await drawingNotes()));
      if (notes.length) setMessage({ kind: "done", title: t(copy ? "recovered" : "opened", name), text: notes.join(" ") });
    } catch (e) {
      setMessage({ kind: "error", title: t("errorTitle", name), text: errorText(e) });
    } finally {
      // açılamayan kopya yerinde kalsın
      if (adopted) await recoveryRelease().catch(() => {});
      autosave.release();
      busy.current = false;
      setWorking("");
    }
  }, []);

  /** `other`: açık proje olsa da yeri sorulur; sonraki kayıtlar yeni dosyaya gider. */
  const saveProject = useCallback(async (other = false) => {
    const { path, project, epsg, visible, work } = latest.current;
    if (busy.current || !path) return;
    busy.current = true;
    let name = "";
    try {
      if (work === null) return setMessage({ kind: "error", title: t("projectSave"), text: t("projectInvalid") });
      const target = (!other && project) || (await pickProjectPath(project || path));
      if (!target) return;
      name = fileName(target);
      setWorking(t("saving", name));
      setMessage(null);
      const written = await projectSave(target, workState());
      setProject(written);
      setSaved({ work, state: JSON.stringify([epsg, visible]) });
      if (target !== project) setMessage({ kind: "done", title: t("saved", fileName(written)), text: t("projectSavedText") });
    } catch (e) {
      setMessage({ kind: "error", title: t("errorSaveTitle", name), text: errorText(e) });
    } finally {
      busy.current = false;
      setWorking("");
    }
  }, []);

  useEffect(() => void startupFile().then((path) => (path ? openFile({ path }) : undefined), () => {}), []);

  // pencere kapanırken kaydedilmemiş çalışma sorulur
  useEffect(() => {
    const stop = getCurrentWindow().onCloseRequested(async (e) => {
      if (latest.current.dirty && !(await confirmDiscard())) return e.preventDefault();
      await autosave.clear();
    });
    return () => void stop.then((f) => f());
  }, []);

  const saveFile = useCallback(async () => {
    if (busy.current || !path) return;
    busy.current = true;
    let name = "";
    try {
      const target = await pickSavePath(path);
      if (!target) return;
      name = fileName(target);
      setWorking(t("saving", name));
      setMessage(null);
      setMessage(savedMessage(name, await saveDrawing(target)));
    } catch (e) {
      setMessage({ kind: "error", title: t("errorSaveTitle", name), text: errorText(e) });
    } finally {
      busy.current = false;
      setWorking("");
    }
  }, [path]);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.key.toLowerCase() === "o") {
        e.preventDefault();
        void openFile();
      } else if (e.ctrlKey && e.key.toLowerCase() === "s") {
        e.preventDefault();
        void (e.shiftKey ? saveFile() : saveProject(e.altKey));
      } else if (e.key === "Home") canvas.current?.zoomAll();
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, [openFile, saveFile, saveProject]);

  const showCursor = useCallback((p: { x: number; y: number } | null) => {
    east.current!.value = p ? formatCoord(p.x) : "–";
    north.current!.value = p ? formatCoord(p.y) : "–";
    cursor.current.at = p;
    terrainPanel.current?.cursor(p);
    void updatePlace();
  }, []);

  /** İmlecin enlemi, boylamı, geoidi. Aynı anda tek istek; bu sırada imleç oynadıysa son yer için yinelenir. */
  const updatePlace = useCallback(async () => {
    const c = cursor.current;
    if (c.running) return;
    c.running = true;
    try {
      for (;;) {
        const { at, epsg } = c;
        const p = at && (await locate(epsg, at.x, at.y).catch(() => null));
        if (c.at !== at || c.epsg !== epsg) continue;
        lat.current!.value = p ? formatDegrees(p.lat) : "–";
        lon.current!.value = p ? formatDegrees(p.lon) : "–";
        geoid.current!.value = p && p.undulation !== null ? `${p.undulation.toFixed(2)} m (${p.model})` : "–";
        outside.current!.hidden = !at || !!p?.inside;
        return;
      }
    } finally {
      c.running = false;
    }
  }, []);

  useEffect(() => void crsList().then(setSystems, (e) => setMessage({ kind: "error", title: t("crs"), text: errorText(e) })), []);

  const changeCrs = (epsg: number) => {
    localStorage.setItem("koordinatSistemi", String(epsg));
    applyCrs(epsg);
  };

  const objects = useMemo(() => drawing?.layers.reduce((n, l) => n + l.count, 0) ?? 0, [drawing]);

  return (
    <>
      <header>
        <strong>PegaXCad+</strong>
        <button onClick={() => void openFile()} title={t("openTitle")} disabled={!!working}>{t("open")}</button>
        <button onClick={() => void saveProject()} title={t("projectSaveTitle")} disabled={!drawing || !!working}>{t("projectSave")}</button>
        {project && <button onClick={() => void saveProject(true)} title={t("projectSaveAsTitle")} disabled={!!working}>{t("projectSaveAs")}</button>}
        <button onClick={saveFile} title={t("saveTitle")} disabled={!drawing || !!working}>{t("save")}</button>
        <button onClick={() => canvas.current?.zoomAll()} title={t("zoomAllTitle")} disabled={!drawing}>{t("zoomAll")}</button>
        <button onClick={() => setTerrain(!terrain)} title={t("terrainTitle")} aria-pressed={terrain} disabled={!drawing}>{t("terrain")}</button>
        <span className="file">
          {dirty && !working && <span className="dirty" role="img" aria-label={t("projectUnsaved")} title={t("projectUnsaved")}>• </span>}
          {working || (project ? `${fileName(project)} — ${fileName(path)}` : fileName(path))}
        </span>
      </header>
      <main>
        {drawing && <Layers drawing={drawing} visible={visible} onChange={setVisible} />}
        <div className="center">
        <div className="stage">
          <Canvas ref={canvas} drawing={drawing} overlay={terrain ? overlay : null} visible={visible} onCursor={showCursor} onRenderer={setRenderer}
            onClick={(p) => terrainPanel.current?.click(p)} onFinish={() => terrainPanel.current?.finish()} />
          {!drawing && !working && (
            <div className="empty">
              <h1>{t("emptyTitle")}</h1>
              <p>{t("emptyHint")}</p>
              <button className="primary" onClick={() => void openFile()}>{t("open")}</button>
              <Recovery onOpen={(copy) => void openFile({ copy })} onMessage={setMessage} />
            </div>
          )}
          {drawing && !drawing.view && <p className="notice">{t("emptyDrawing")}</p>}
          {message && (
            <div className={`message ${message.kind}`} role={message.kind === "error" ? "alert" : "status"}>
              <div><strong>{message.title}</strong><p>{message.text}</p></div>
              <button onClick={() => setMessage(null)}>{t("dismiss")}</button>
            </div>
          )}
        </div>
        <div ref={setDock} className="dock" hidden={!terrain} />
        </div>
        {/* kapanınca ayarlar korunur; yeni çizimde sıfırlanır */}
        {drawing && <TerrainPanel key={opened} ref={terrainPanel} open={terrain} path={path} canvas={canvas} dock={dock} onOverlay={setOverlay} onMessage={setMessage}
          initial={initial} onWork={setWork} />}
      </main>
      <footer>
        <span className="coord">{t("east")} <output ref={east}>–</output></span>
        <span className="coord">{t("north")} <output ref={north}>–</output></span>
        <CrsPicker list={systems} epsg={epsg} onChange={changeCrs} />
        <span className="outside" ref={outside} title={t("outsideTitle")} hidden>{t("outside")}</span>
        <span className="coord">{t("latitude")} <output ref={lat}>–</output></span>
        <span className="coord">{t("longitude")} <output ref={lon}>–</output></span>
        <span className="coord" title={t("geoidTitle")}>{t("geoid")} <output ref={geoid}>–</output></span>
        <span className="right">
          {drawing && <span>{t("objects", formatCount(objects))}</span>}
          {drawing && <span>{t("segments", formatCount(drawing.segments.length / 4))}</span>}
          <span>{renderer}</span>
        </span>
      </footer>
    </>
  );
}

function Layers({ drawing, visible, onChange }: { drawing: Drawing; visible: boolean[]; onChange(v: boolean[]): void }) {
  const all = (on: boolean) => onChange(visible.map(() => on));
  return (
    <aside>
      <h2>{t("layers")} <small>{drawing.layers.length}</small></h2>
      <div className="row">
        <button onClick={() => all(true)}>{t("allOn")}</button>
        <button onClick={() => all(false)}>{t("allOff")}</button>
      </div>
      <ul>
        {drawing.layers.map((l, i) => (
          <li key={i}>
            <label title={l.name}>
              <input
                type="checkbox"
                checked={visible[i]}
                aria-label={t("layerToggle", l.name)}
                onChange={(e) => onChange(visible.with(i, e.target.checked))}
              />
              <i style={{ background: css(l.color) }} />
              <span className="name">{l.name}</span>
              <small>{formatCount(l.count)}</small>
            </label>
          </li>
        ))}
      </ul>
    </aside>
  );
}
