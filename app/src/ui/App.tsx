import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Drawing } from "../drawing/wire";
import { formatCoord, formatCount, t } from "../i18n";
import { css } from "../render/texts";
import { errorText, fileName, openDrawing, pickFile, pickSavePath, saveDrawing } from "./api";
import { Canvas, type CanvasHandle } from "./Canvas";

export function App() {
  const [drawing, setDrawing] = useState<Drawing | null>(null);
  const [path, setPath] = useState("");
  const [visible, setVisible] = useState<boolean[]>([]);
  /** süren işin iletisi */
  const [working, setWorking] = useState("");
  const [message, setMessage] = useState<{ kind: "error" | "done"; title: string; text: string } | null>(null);
  const [renderer, setRenderer] = useState("");
  const canvas = useRef<CanvasHandle>(null);
  const east = useRef<HTMLOutputElement>(null);
  const north = useRef<HTMLOutputElement>(null);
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
      const { written, dropped, outlined } = await saveDrawing(target);
      const text = [t("savedObjects", formatCount(written))];
      if (dropped) text.push(t("savedDropped", formatCount(dropped)));
      if (outlined) text.push(t("savedOutlined", formatCount(outlined)));
      setMessage({ kind: "done", title: t("saved", name), text: text.join(" ") });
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
  }, []);

  const objects = useMemo(() => drawing?.layers.reduce((n, l) => n + l.count, 0) ?? 0, [drawing]);

  return (
    <>
      <header>
        <strong>PegaXCad+</strong>
        <button onClick={openFile} title={t("openTitle")} disabled={!!working}>{t("open")}</button>
        <button onClick={saveFile} title={t("saveTitle")} disabled={!drawing || !!working}>{t("save")}</button>
        <button onClick={() => canvas.current?.zoomAll()} title={t("zoomAllTitle")} disabled={!drawing}>{t("zoomAll")}</button>
        <span className="file">{working || fileName(path)}</span>
      </header>
      <main>
        {drawing && <Layers drawing={drawing} visible={visible} onChange={setVisible} />}
        <div className="stage">
          <Canvas ref={canvas} drawing={drawing} visible={visible} onCursor={showCursor} onRenderer={setRenderer} />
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
      </main>
      <footer>
        <span className="coord">{t("east")} <output ref={east}>–</output></span>
        <span className="coord">{t("north")} <output ref={north}>–</output></span>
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
