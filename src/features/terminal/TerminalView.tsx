import { useEffect, useId, useReducer, useRef } from "react";
import * as reg from "./registry";
import { Button } from "../../shared/ui";
import { tr } from "../../shared/i18n";
import { TermFind } from "../find/TermFind";
import { useFind, useFindSurface } from "../find/store";

/** runの端末を表示する。アンマウントしてもxtermと購読は保持される。findable=false：⌘F を使わない（エディタは自分の検索を持つ） */
export function TerminalView({ runId, live, autoFocus = false, findable = true }: { runId: string; live: boolean; autoFocus?: boolean; findable?: boolean }) {
  const host = useRef<HTMLDivElement>(null);
  const wrap = useRef<HTMLDivElement>(null);
  const findKey = useId();
  useFindSurface(findKey, wrap, findable);
  const finding = useFind((s) => s.open === findKey);
  const [, force] = useReducer((x: number) => x + 1, 0);
  useEffect(() => {
    if (!host.current) return;
    const e = reg.mount(runId, host.current, autoFocus);
    e.listeners.add(force);
    const ro = new ResizeObserver(() => reg.refit(runId));
    ro.observe(host.current);
    return () => {
      ro.disconnect();
      e.listeners.delete(force);
      reg.unmount(runId);
    };
  }, [runId]); // eslint-disable-line react-hooks/exhaustive-deps
  const e = reg.hasEntry(runId) ? reg.getEntry(runId) : null;
  return (
    <div className="term-wrap" ref={wrap}>
      {finding && <TermFind runId={runId} />}
      {e?.attachError && (
        <div className="term-banner term-banner-muted">
          {tr(<>出力なし：{e.attachError}</>, <>No output: {e.attachError}</>)}
        </div>
      )}
      {e?.detachedReason && (
        <div className="term-banner">
          {e.detachedReason}
          <Button size="sm" icon="refresh" onClick={() => reg.reattach(runId)} title={tr("再表示", "Show again")} />
        </div>
      )}
      {e?.attached && e.replayed > 0 && !live && <div className="term-banner term-banner-muted">{tr("終了", "Exited")}</div>}
      <div className="term-host" ref={host} onClick={() => reg.focus(runId)} />
    </div>
  );
}
