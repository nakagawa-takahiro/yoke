// サイドメニュー左上のペンギン（DEC-116）。稼働中のセッション全体の状態を、動きで見せる飾り。
// 件数・状態の文字はステータスラインとセッションの一覧にあるので、これだけに頼らせない。
import { useEffect, useMemo, useState } from "react";
import { call } from "../shared/ipc";
import { useQuery } from "../shared/useQuery";
import { labels, tr } from "../shared/i18n";
import { type Dot, MASCOT_COLS, MASCOT_ROWS, type MascotFrame, type MascotRun, type MascotState, mascotFrames, mascotState } from "./mascot";

/** 1ドットの大きさ(px)。2pxだと頭がヘッダー上端に付くので1.5px（Retinaなら3物理px） */
const DOT_PX = 1.5;

const LABEL: Record<MascotState, string> = labels(() => ({
  working: tr("作業中", "Working"),
  waiting: tr("承認・入力待ち", "Needs approval or input"),
  finished: tr("応答終了", "Response finished"),
  unknown: tr("状態不明", "Status unknown"),
  idle: tr("稼働なし", "Nothing running"),
}));

const FILL: Record<Dot, string> = {
  C: "var(--ms-coat)",
  c: "var(--ms-coat-dark)",
  W: "var(--ms-belly)",
  K: "var(--ms-ink)",
  P: "var(--ms-beak)",
  w: "var(--ms-sled)",
  d: "var(--ms-sled-dark)",
  L: "var(--ms-load)",
  l: "var(--ms-load-dark)",
  g: "var(--ms-ground)",
  O: "var(--amber)",
  I: "var(--info)",
  Q: "var(--text-3)",
};

/** 動かさないとき：macOSの「視差効果を減らす」がオン、またはウィンドウが見えていない */
function useStill(): boolean {
  const [still, setStill] = useState(false);
  useEffect(() => {
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)");
    const update = () => setStill(reduce.matches || document.hidden);
    update();
    reduce.addEventListener("change", update);
    document.addEventListener("visibilitychange", update);
    return () => {
      reduce.removeEventListener("change", update);
      document.removeEventListener("visibilitychange", update);
    };
  }, []);
  return still;
}

function useFrame(frames: MascotFrame[]): MascotFrame {
  const still = useStill();
  const [i, setI] = useState(0);
  useEffect(() => setI(0), [frames, still]);
  const current = frames[i % frames.length];
  useEffect(() => {
    if (still || frames.length < 2) return;
    const timer = setTimeout(() => setI((n) => (n + 1) % frames.length), current.ms);
    return () => clearTimeout(timer);
  }, [still, frames, current]);
  return current;
}

export function Penguin() {
  const runs = useQuery(["runs", "attention"], () => call<MascotRun[]>("session_list", { filter: { liveOnly: true, includeAssistant: true } }), []);
  if (runs.error) return <PenguinView state="unknown" running={0} />;
  if (!runs.data) return null; // 取得するまでは、動いていないと決めつけない
  return <PenguinView {...mascotState(runs.data)} />;
}

function PenguinView({ state, running }: { state: MascotState; running: number }) {
  const frames = useMemo(() => mascotFrames(state, running), [state, running]);
  const { paths } = useFrame(frames);
  const label = running > 0 ? tr(`${LABEL[state]}（稼働 ${running}）`, `${LABEL[state]} (${running} running)`) : LABEL[state];
  return (
    <span className="mascot" role="img" aria-label={label} title={label}>
      <svg width={MASCOT_COLS * DOT_PX} height={MASCOT_ROWS * DOT_PX} viewBox={`0 0 ${MASCOT_COLS} ${MASCOT_ROWS}`} shapeRendering="crispEdges" aria-hidden="true">
        {paths.map(([dot, d]) => (
          <path key={dot} d={d} fill={FILL[dot]} />
        ))}
      </svg>
    </span>
  );
}
