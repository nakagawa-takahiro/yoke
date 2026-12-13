// テーマ作成ダイアログの入力 → unit_plan の要求（純粋関数。vitestで検証）。
import { tr } from "../../shared/i18n";
export interface UnitRepoChoice {
  /** 空なら共通のブランチ */
  branch: string;
  /** ブランチを使わずコミットを開く（同じブランチが本線で開かれているときの読む用途） */
  detached: boolean;
}

export interface UnitDraft {
  slug: string;
  /** プロジェクトのルートからの相対パス → 選択 */
  repos: Record<string, UnitRepoChoice>;
  /** 選んだ順（テーマ内の並び順・.code-workspaceの順） */
  order: string[];
  branch: string;
  base: string;
  fetch: boolean;
  goal: string;
  focus: string;
  issues: string;
}

export function emptyUnitDraft(goal = ""): UnitDraft {
  return { slug: "", repos: {}, order: [], branch: "", base: "", fetch: true, goal, focus: "", issues: "" };
}

export function toggleRepo(d: UnitDraft, repo: string, on: boolean): UnitDraft {
  const repos = { ...d.repos };
  if (on) repos[repo] = repos[repo] ?? { branch: "", detached: false };
  else delete repos[repo];
  const order = on ? (d.order.includes(repo) ? d.order : [...d.order, repo]) : d.order.filter((r) => r !== repo);
  return { ...d, repos, order };
}

export function setRepoChoice(d: UnitDraft, repo: string, patch: Partial<UnitRepoChoice>): UnitDraft {
  if (!d.repos[repo]) return d;
  return { ...d, repos: { ...d.repos, [repo]: { ...d.repos[repo], ...patch } } };
}

/** 英字の大文字・空白・記号を、テーマの名前に使える形へ寄せる（入力補助。最終判定はRust側） */
export function normalizeSlug(s: string): string {
  return s
    .toLowerCase()
    .replace(/[\s/]+/g, "-")
    .replace(/[^a-z0-9._-]/g, "")
    .replace(/^[._-]+/, "")
    .slice(0, 64);
}

export function defaultBranch(slug: string): string {
  return `work/${slug || tr("<名前>", "<name>")}`;
}

export function buildUnitRequest(d: UnitDraft) {
  return {
    slug: d.slug.trim(),
    branch: d.branch.trim() || null,
    base: d.base.trim() || null,
    fetch: d.fetch,
    goal: d.goal,
    focus: d.focus.trim(),
    issues: d.issues
      .split(/[,、\s]+/)
      .map((s) => s.trim())
      .filter(Boolean),
    repos: d.order
      .filter((r) => d.repos[r])
      .map((r) => ({ repo: r, branch: d.repos[r].branch.trim() || null, detached: d.repos[r].detached })),
  };
}

/** ブランチ入力の候補：手元のブランチ → originだけにあるブランチ（origin/を外す）。 */
export function branchCandidates(local: string[], remote: string[]): string[] {
  const out: string[] = [];
  for (const b of local) if (!out.includes(b)) out.push(b);
  for (const r of remote) {
    const b = r.startsWith("origin/") ? r.slice(7) : r;
    if (b && b !== "HEAD" && !out.includes(b)) out.push(b);
  }
  return out;
}
