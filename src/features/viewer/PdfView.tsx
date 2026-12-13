// PDFの表示。pdf.js を必要になったときに読み込み、画面の近くのページだけを描く。
// PDFの中のスクリプト・フォーム・外部リンクは扱わない（表示と文字の選択だけ）。
import { useCallback, useEffect, useRef, useState } from "react";
import type { PDFDocumentProxy } from "pdfjs-dist";
import workerUrl from "pdfjs-dist/legacy/build/pdf.worker.min.mjs?url";
import { Loading } from "../../shared/ui";
import { tr } from "../../shared/i18n";

const MAX_CANVAS_PX = 16_000_000;
const ZOOMS = [0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4];

type Lib = typeof import("pdfjs-dist");
let lib: Promise<Lib> | null = null;
function loadLib(): Promise<Lib> {
  lib ??= import("pdfjs-dist/legacy/build/pdf.mjs").then((m) => {
    const l = m as unknown as Lib;
    l.GlobalWorkerOptions.workerSrc = workerUrl;
    return l;
  });
  // 読み込みに失敗したら、次に開いたときにやり直せるようにする
  lib.catch(() => (lib = null));
  return lib;
}

const asset = (dir: string) => new URL(`/pdfjs/${dir}/`, window.location.href).href;

function explain(e: unknown): string {
  const name = (e as { name?: string })?.name;
  if (name === "PasswordException") return tr("パスワード付きのPDFは表示できません。Finderからプレビュー.appなどで開いてください。", "Password-protected PDFs can't be displayed. Open it from Finder in an app such as Preview.");
  if (name === "InvalidPDFException") return tr("PDFが壊れているため表示できません。", "The PDF is damaged and can't be displayed.");
  return tr(`PDFを表示できません（${String((e as Error)?.message ?? e).slice(0, 200)}）`, `Can't display the PDF (${String((e as Error)?.message ?? e).slice(0, 200)})`);
}

export function PdfView({ bytes }: { bytes: Uint8Array<ArrayBuffer> }) {
  const [loaded, setLoaded] = useState<{ lib: Lib; doc: PDFDocumentProxy; w: number; h: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [zoom, setZoom] = useState<number | "fit">("fit");
  const [page, setPage] = useState(1);
  const [width, setWidth] = useState(0);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let alive = true;
    let task: ReturnType<Lib["getDocument"]> | null = null;
    setError(null);
    (async () => {
      const l = await loadLib();
      if (!alive) return;
      task = l.getDocument({
        // pdf.js がバッファを自分のものにする（workerへ移す）ので写しを渡す
        data: bytes.slice(),
        cMapUrl: asset("cmaps"),
        standardFontDataUrl: asset("standard_fonts"),
        wasmUrl: asset("wasm"),
        // CSPで wasm を許可しないため、JavaScript版の復号を使う
        useWasm: false,
        enableXfa: false,
      });
      const doc = await task.promise;
      const vp = (await doc.getPage(1)).getViewport({ scale: 1 });
      if (alive) setLoaded({ lib: l, doc, w: vp.width, h: vp.height });
    })().catch((e) => alive && setError(explain(e)));
    return () => {
      alive = false;
      void task?.destroy();
    };
  }, [bytes]);

  useEffect(() => {
    const el = box.current;
    if (!el) return;
    // 幅の変更のたびに全ページを描き直さないよう、少し待つ
    let t: ReturnType<typeof setTimeout> | null = null;
    setWidth(el.clientWidth);
    const ro = new ResizeObserver(() => {
      if (t) clearTimeout(t);
      t = setTimeout(() => setWidth(el.clientWidth), 120);
    });
    ro.observe(el);
    return () => {
      ro.disconnect();
      if (t) clearTimeout(t);
    };
  }, []);

  const fit = loaded && width ? Math.max(0.2, Math.min(3, (width - 32) / loaded.w)) : 1;
  const scale = zoom === "fit" ? fit : zoom;
  const step = (d: 1 | -1) => {
    const next = d > 0 ? ZOOMS.find((z) => z > scale + 0.01) : [...ZOOMS].reverse().find((z) => z < scale - 0.01);
    if (next) setZoom(next);
  };
  const goto = (n: number) => box.current?.querySelector(`[data-page="${n}"]`)?.scrollIntoView({ block: "start" });
  const onScroll = useCallback(() => {
    const el = box.current;
    if (!el) return;
    const mid = el.getBoundingClientRect().top + el.clientHeight / 3;
    let cur = 1;
    for (const p of el.querySelectorAll<HTMLElement>("[data-page]")) {
      if (p.getBoundingClientRect().top > mid) break;
      cur = Number(p.dataset.page);
    }
    setPage(cur);
  }, []);
  const n = loaded?.doc.numPages ?? 0;

  return (
    <div className="pdf">
      {loaded && !error && (
        <div className="csv-bar row small">
          <button className="iconbtn" aria-label={tr("前のページ", "Previous page")} title={tr("前のページ", "Previous page")} disabled={page <= 1} onClick={() => goto(page - 1)}>
            ↑
          </button>
          <button className="iconbtn" aria-label={tr("次のページ", "Next page")} title={tr("次のページ", "Next page")} disabled={page >= n} onClick={() => goto(page + 1)}>
            ↓
          </button>
          <span className="dim">
            {tr(<>{page} / {n} ページ</>, <>Page {page} / {n}</>)}
          </span>
          <div className="spacer" />
          <button className="iconbtn" aria-label={tr("縮小", "Zoom out")} title={tr("縮小", "Zoom out")} onClick={() => step(-1)}>
            −
          </button>
          <span className="dim pdf-zoom">{Math.round(scale * 100)}%</span>
          <button className="iconbtn" aria-label={tr("拡大", "Zoom in")} title={tr("拡大", "Zoom in")} onClick={() => step(1)}>
            +
          </button>
          <button className="btn btn-ghost btn-sm" disabled={zoom === "fit"} onClick={() => setZoom("fit")}>
            {tr("幅に合わせる", "Fit width")}
          </button>
        </div>
      )}
      <div ref={box} className="pdf-scroll" tabIndex={0} aria-label="PDF" onScroll={onScroll}>
        {error ? <div className="file-note" role="alert">{error}</div> : !loaded ? <Loading label={tr("PDFを読み込み中", "Loading PDF")} /> : Array.from({ length: n }, (_, i) => <Page key={i} lib={loaded.lib} doc={loaded.doc} num={i + 1} scale={scale} guess={loaded} root={box} />)}
      </div>
    </div>
  );
}

/** 1ページ。画面から離れている間はcanvasを持たない（大きさだけ保つ）。 */
function Page({ lib, doc, num, scale, guess, root }: { lib: Lib; doc: PDFDocumentProxy; num: number; scale: number; guess: { w: number; h: number }; root: React.RefObject<HTMLDivElement | null> }) {
  const el = useRef<HTMLDivElement>(null);
  const [near, setNear] = useState(false);
  // 描くまでは1ページ目の大きさで場所を取る
  const [size, setSize] = useState({ w: guess.w, h: guess.h });
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!el.current) return;
    const io = new IntersectionObserver((es) => setNear(es[es.length - 1].isIntersecting), { root: root.current, rootMargin: "100% 0px" });
    io.observe(el.current);
    return () => io.disconnect();
  }, [root]);
  useEffect(() => {
    const host = el.current;
    if (!near || !host) return;
    let alive = true;
    let render: { cancel: () => void; promise: Promise<void> } | null = null;
    let text: { cancel: () => void } | null = null;
    const canvas = document.createElement("canvas");
    const layer = document.createElement("div");
    layer.className = "textLayer";
    (async () => {
      const p = await doc.getPage(num);
      if (!alive) return;
      const vp = p.getViewport({ scale });
      const base = p.getViewport({ scale: 1 });
      setSize({ w: base.width, h: base.height });
      setFailed(false);
      const dpr = Math.min(window.devicePixelRatio || 1, Math.sqrt(MAX_CANVAS_PX / (vp.width * vp.height)));
      canvas.width = Math.max(1, Math.floor(vp.width * dpr));
      canvas.height = Math.max(1, Math.floor(vp.height * dpr));
      const r = p.render({ canvas, viewport: vp, transform: [dpr, 0, 0, dpr, 0, 0] });
      render = r;
      await r.promise;
      if (!alive) return;
      host.append(canvas);
      const t = new lib.TextLayer({ textContentSource: p.streamTextContent(), container: layer, viewport: vp });
      text = t;
      host.append(layer);
      await t.render();
    })().catch((e) => {
      const name = (e as { name?: string })?.name;
      if (alive && name !== "RenderingCancelledException" && name !== "AbortException") setFailed(true);
    });
    return () => {
      alive = false;
      render?.cancel();
      text?.cancel();
      canvas.remove();
      layer.remove();
      // WebKitはcanvasのメモリをすぐに返さないことがある
      canvas.width = canvas.height = 0;
    };
  }, [near, doc, num, scale, lib]);
  const style = { width: size.w * scale, height: size.h * scale, "--scale-factor": scale, "--total-scale-factor": scale, "--user-unit": 1, "--scale-round-x": "1px", "--scale-round-y": "1px" } as React.CSSProperties;
  return (
    <div ref={el} className="pdf-page" data-page={num} style={style}>
      {failed && <div className="file-note">{tr(<>{num}ページを描画できませんでした</>, <>Couldn't render page {num}</>)}</div>}
    </div>
  );
}
