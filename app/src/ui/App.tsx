import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Drawing } from "../drawing/wire";
import { formatCoord, formatCount, formatDegrees, t } from "../i18n";
import { css } from "../render/texts";
import { crsList, errorText, fileName, locate, openDrawing, pickFile, pickSavePath, savedMessage, saveDrawing, type Crs, type Message } from "./api";
import { Canvas, type CanvasHandle } from "./Canvas";
import { CrsPicker } from "./CrsPicker";
import { TerrainPanel, type TerrainHandle } from "./TerrainPanel";

/** TUREF / TM30 */
const DEFAULT_CRS = 5254;

export function App() {
  const [drawing, setDrawing] = useState<Drawing | null>(null);
  const [path, setPath] = useState("");
  const [visible, setVisible] = useState<boolean[]>([]);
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
  const [epsg, setEpsg] = useState(() => Number(localStorage.getItem("koordinatSistemi")) || DEFAULT_CRS);
  const cursor = useRef({ at: null as { x: number; y: number } | null, epsg, running: false });
  const busy = useRef(false);

  const openFile = useCallback(async () => {
    if (busy.current) return;
    busy.current = true;
    let name = "";
    try {
      const path = await pickFile();
      if (!path) return;
      name = fileName(path);
      setWorking(t("loading", name));
      setMessage(null);
      const d = await openDrawing(path);
      setOverlay(null);
      setOpened((n) => n + 1);
      setDrawing(d);
      setVisible(d.layers.map((l) => l.visible));
      setPath(path);
    } catch (e) {
      setMessage({ kind: "error", title: t("errorTitle", name), text: errorText(e) });
    } finally {
      busy.current = false;
      setWorking("");
    }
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
      } else if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "s") {
        e.preventDefault();
        void saveFile();
      } else if (e.key === "Home") canvas.current?.zoomAll();
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, [openFile, saveFile]);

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
    setEpsg(epsg);
    localStorage.setItem("koordinatSistemi", String(epsg));
    cursor.current.epsg = epsg;
    void updatePlace();
  };

  const objects = useMemo(() => drawing?.layers.reduce((n, l) => n + l.count, 0) ?? 0, [drawing]);

  return (
    <>
      <header>
        <strong>PegaXCad+</strong>
        <button onClick={openFile} title={t("openTitle")} disabled={!!working}>{t("open")}</button>
        <button onClick={saveFile} title={t("saveTitle")} disabled={!drawing || !!working}>{t("save")}</button>
        <button onClick={() => canvas.current?.zoomAll()} title={t("zoomAllTitle")} disabled={!drawing}>{t("zoomAll")}</button>
        <button onClick={() => setTerrain(!terrain)} title={t("terrainTitle")} aria-pressed={terrain} disabled={!drawing}>{t("terrain")}</button>
        <span className="file">{working || fileName(path)}</span>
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
              <button className="primary" onClick={openFile}>{t("open")}</button>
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
        {drawing && <TerrainPanel key={opened} ref={terrainPanel} open={terrain} path={path} canvas={canvas} dock={dock} onOverlay={setOverlay} onMessage={setMessage} />}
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
