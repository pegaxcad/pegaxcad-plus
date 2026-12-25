// Eklentinin çalıştığı iş parçacığının başı: dışarıyla tek yol `pegax` iletileridir. Eklentinin kodu bunun ardına eklenir.
"use strict";
(() => {
  const post = self.postMessage.bind(self);
  // ağ, depolama, başka iş parçacığı ve öteki pencerelerle konuşma kapalıdır
  for (const k of ["fetch", "XMLHttpRequest", "WebSocket", "WebSocketStream", "WebTransport", "EventSource", "importScripts", "Worker", "SharedWorker", "BroadcastChannel", "indexedDB", "caches", "cookieStore", "navigator", "postMessage", "Notification", "RTCPeerConnection"]) {
    for (let o = self; o; o = Object.getPrototypeOf(o)) if (Object.getOwnPropertyDescriptor(o, k)?.configurable) delete o[k];
    Object.defineProperty(self, k, { value: undefined, writable: false, configurable: false });
  }
  let last = 0;
  const waiting = new Map();
  const own = new Map();
  const ask = (what, arg) => new Promise((ok, no) => {
    waiting.set(++last, [ok, no]);
    post({ ask: last, what, arg });
  });
  const define = (kind, run) => (o) => {
    if (!o || typeof o.id !== "string" || typeof o.title !== "string" || typeof o[run] !== "function") throw new Error(`${kind}: id, title, ${run}`);
    own.set(`${kind}:${o.id}`, o[run].bind(o));
    post({ define: kind, spec: JSON.parse(JSON.stringify(o)) });
  };
  Object.defineProperty(self, "pegax", {
    value: Object.freeze({
      version: 1,
      /** { id, title, run() } */
      command: define("command", "run"),
      /** { id, title, fields: [{ name, title, value }], buttons: [{ name, title }], run(button, values) → { rows: [[ad, değer]] } } */
      panel: define("panel", "run"),
      /** { id, title, fields, build(values, [x, y]) → biçimler } */
      object: define("object", "build"),
      /** seçili nesneler: { id, kind, layer, name, length, area, points } */
      selection: () => ask("selection"),
      /** sorgu dilinin bulduğu nesneler: "tür = alan" */
      query: (text) => ask("query", String(text)),
      add: (shapes, layer) => ask("add", { shapes, layer }),
      remove: (ids) => ask("remove", ids),
      move: (ids, dx, dy) => ask("move", { ids, d: [dx, dy] }),
      change: (ids, props) => ask("change", { ids, props }),
      select: (ids) => ask("select", ids),
      log: (text) => post({ log: String(text) }),
    }),
    writable: false, configurable: false,
  });
  self.addEventListener("message", async ({ data: m }) => {
    if (m.reply) {
      const [ok, no] = waiting.get(m.reply) ?? [];
      waiting.delete(m.reply);
      return m.error === undefined ? ok?.(m.value) : no?.(new Error(m.error));
    }
    try {
      post({ done: m.run, value: (await own.get(m.of)(...m.args)) ?? null });
    } catch (e) {
      post({ done: m.run, error: String(e?.message ?? e) });
    }
  });
})();
