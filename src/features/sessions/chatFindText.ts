// チャットの検索（DEC-106）：閉じていて画面に出ていない文。開いていれば画面の文を探すので null。
interface FindableItem {
  kind: string;
  text: string | null;
  tool: { input: string | null; output: string | null; diff: { text: string }[] | null } | null;
}

export function hiddenTextOf(it: FindableItem, state: { toolOpen: boolean; detailsOpen: boolean }): string | null {
  if (it.kind === "thinking") return state.detailsOpen ? null : it.text;
  if (it.kind === "tool" && it.tool && !state.toolOpen) {
    const parts = [it.tool.input, ...(it.tool.diff ?? []).map((l) => l.text), it.tool.output].filter((s): s is string => !!s);
    return parts.length ? parts.join("\n") : null;
  }
  return null;
}
