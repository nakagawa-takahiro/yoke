// 判断記録（docs/adr/DEC-xx.md、MADR 形式）の検査。書き方は docs/13-decisions-and-open-questions.md、形は docs/adr/TEMPLATE.md。
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const KEYS = ["status", "date", "amends", "amended-by", "related", "decision-makers", "consulted", "informed"];
const LIST_KEYS = new Set(["amends", "amended-by", "related"]);
const STATUS = /^(?:proposed|accepted|rejected|deprecated|superseded by (DEC-\d+))$/;
// MADR の見出しの順。Context と Decision Outcome は必須
const SECTIONS = ["Context and Problem Statement", "Decision Drivers", "Considered Options", "Decision Outcome", "Pros and Cons of the Options", "More Information"];
const REQUIRED = ["Context and Problem Statement", "Decision Outcome"];

export function parseDecision(id, text) {
  const errors = [];
  const match = text.match(/^---\n([\s\S]*?)\n---\n/);
  if (!match) return { id, meta: {}, errors: [`${id}: front matter (---) がない`] };
  const meta = {};
  for (const line of match[1].split("\n")) {
    const kv = line.match(/^([a-z-]+): (.*)$/);
    if (!kv) { errors.push(`${id}: front matter の行が読めない: ${line}`); continue; }
    const [, key, value] = kv;
    if (!KEYS.includes(key)) errors.push(`${id}: 知らないキー ${key}`);
    if (LIST_KEYS.has(key)) {
      const list = value.match(/^\[(.*)\]$/);
      if (!list) { errors.push(`${id}: ${key} は [DEC-x, DEC-y] の形にする`); continue; }
      meta[key] = list[1].split(",").map((s) => s.trim()).filter(Boolean);
      for (const ref of meta[key]) if (!/^DEC-\d+$/.test(ref)) errors.push(`${id}: ${key} に DEC 番号でないもの: ${ref}`);
    } else meta[key] = value;
  }
  if (!STATUS.test(meta.status ?? "")) errors.push(`${id}: status が不正: ${meta.status ?? "(なし)"}（proposed／accepted／rejected／deprecated／superseded by DEC-x）`);
  if (!/^\d{4}-\d\d-\d\d$/.test(meta.date ?? "")) errors.push(`${id}: date は YYYY-MM-DD にする`);
  const body = text.slice(match[0].length);
  const title = body.match(/^\s*# (DEC-\d+)：(.+)$/m);
  if (!title || title[1] !== id) errors.push(`${id}: 題名は「# ${id}：…」にする`);
  const headings = [...body.matchAll(/^## (.+)$/gm)].map((m) => m[1].trim());
  let last = -1;
  for (const heading of headings) {
    const index = SECTIONS.indexOf(heading);
    if (index < 0) errors.push(`${id}: MADR にない見出し: ## ${heading}`);
    else if (index <= last) errors.push(`${id}: 見出しの順が違う: ## ${heading}`);
    else last = index;
  }
  for (const heading of REQUIRED) if (!headings.includes(heading)) errors.push(`${id}: ## ${heading} がない`);
  return { id, meta, title: title?.[2], errors };
}

const num = (id) => Number(id.slice(4));

export function validateDecisions(root) {
  const dir = join(root, "docs/adr");
  const ids = readdirSync(dir).filter((f) => /^DEC-\d+\.md$/.test(f)).map((f) => f.slice(0, -3)).sort((a, b) => num(a) - num(b));
  const decisions = new Map(ids.map((id) => [id, parseDecision(id, readFileSync(join(dir, `${id}.md`), "utf8"))]));
  const failures = [...decisions.values()].flatMap((d) => d.errors);
  const refs = (d, key) => d.meta[key] ?? [];
  for (const d of decisions.values()) {
    for (const key of ["amends", "amended-by", "related"]) for (const ref of refs(d, key)) if (!decisions.has(ref)) failures.push(`${d.id}: ${key} の ${ref} がない`);
    const superseded = d.meta.status?.match(STATUS)?.[1];
    if (superseded && !decisions.has(superseded)) failures.push(`${d.id}: superseded by の ${superseded} がない`);
    // amends と amended-by は往復でそろえる
    for (const ref of refs(d, "amends")) if (decisions.has(ref) && !refs(decisions.get(ref), "amended-by").includes(d.id)) failures.push(`${ref}: amended-by に ${d.id} を足す（${d.id} の amends にある）`);
    for (const ref of refs(d, "amended-by")) if (decisions.has(ref) && !refs(decisions.get(ref), "amends").includes(d.id)) failures.push(`${ref}: amends に ${d.id} を足す（${d.id} の amended-by にある）`);
  }
  // 一覧（docs/13）に1件1行、日付はファイルと同じ
  const list = readFileSync(join(root, "docs/13-decisions-and-open-questions.md"), "utf8");
  const rows = [...list.matchAll(/^\| \[(DEC-\d+)\]\(adr\/(DEC-\d+)\.md\) \| .+ \| (\S+) \|$/gm)];
  const seen = new Set();
  for (const [, id, file, date] of rows) {
    if (id !== file) failures.push(`docs/13: ${id} のリンク先が ${file}.md`);
    if (seen.has(id)) failures.push(`docs/13: ${id} が2行ある`);
    seen.add(id);
    if (!decisions.has(id)) failures.push(`docs/13: ${id} のファイルがない`);
    else if (decisions.get(id).meta.date !== date) failures.push(`docs/13: ${id} の日付 ${date} がファイル（${decisions.get(id).meta.date}）と違う`);
  }
  for (const id of ids) if (!seen.has(id)) failures.push(`docs/13: ${id} の行がない`);
  return { count: ids.length, failures };
}
