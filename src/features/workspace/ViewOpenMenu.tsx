import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Icon } from "../../shared/ui";
import { openViewInWorkspace } from "./actions";
import { type OpenWhere, type ViewRef } from "./layout";
import { tr } from "../../shared/i18n";

/** 押すと開く（表示中ならそこへ移る）。▾ で開く場所を選ぶ。ペインのヘッダーで切れないよう、メニューはbodyへ描画する。 */
export function ViewOpenMenu({ view, from, label = tr("開く", "Open"), size = "sm" }: { view: ViewRef; from?: { tabId: string; paneId: string }; label?: string; size?: "sm" | "md" }) {
  const [pos, setPos] = useState<{ top: number; left: number } | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!pos) return;
    menu.current?.querySelector("button")?.focus();
    const close = (e: MouseEvent) => {
      if (!button.current?.contains(e.target as Node) && !menu.current?.contains(e.target as Node)) setPos(null);
    };
    const resize = () => setPos(null);
    window.addEventListener("mousedown", close);
    window.addEventListener("resize", resize);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("resize", resize);
    };
  }, [pos]);
  const options: { where: OpenWhere; label: string; icon: string }[] = [
    { where: "tab", label: tr("新しいタブ", "New tab"), icon: "plus" },
    { where: "row", label: tr("右に分割", "Split right"), icon: "split-row" },
    { where: "col", label: tr("下に分割", "Split down"), icon: "split-col" },
  ];
  return (
    <>
      <span className="split-btn">
      <button className={`btn btn-${size}`} title={label} aria-label={label} onClick={(e) => {
        e.stopPropagation();
        openViewInWorkspace(view, "auto", from);
      }}>
        <span className="view-open-label">{label}</span>
      </button>
      <button ref={button} className={`btn btn-${size}`} title={tr("開く場所", "Where to open")} aria-label={tr(`${label}（開く場所）`, `${label} (where to open)`)} aria-haspopup="menu" aria-expanded={!!pos} onClick={(e) => {
        e.stopPropagation();
        const r = e.currentTarget.getBoundingClientRect();
        setPos(pos ? null : { top: Math.min(r.bottom + 4, window.innerHeight - 130), left: Math.max(4, Math.min(r.right - 210, window.innerWidth - 214)) });
      }}>
        <Icon name="chevron" size={12} />
      </button>
      </span>
      {pos && createPortal(
        <div ref={menu} role="menu" aria-label={label} className="menu view-open-menu" style={{ top: pos.top, left: pos.left }} onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.stopPropagation();
            setPos(null);
            button.current?.focus();
          } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            const buttons = [...e.currentTarget.querySelectorAll("button")];
            const i = buttons.indexOf(document.activeElement as HTMLButtonElement);
            buttons[(i + (e.key === "ArrowDown" ? 1 : -1) + buttons.length) % buttons.length]?.focus();
          } else if (e.key === "Tab") setPos(null);
        }}>
          {options.map((o) => <button key={o.where} role="menuitem" className="menu-item" onClick={() => {
            setPos(null);
            openViewInWorkspace(view, o.where, from);
          }}><Icon name={o.icon} size={14} />{o.label}</button>)}
        </div>, document.body,
      )}
    </>
  );
}
