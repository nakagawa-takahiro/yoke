import { describe, expect, it } from "vitest";
import { continuationRequest, type HandoffDraft } from "./continuation";

const draft: HandoffDraft = {
  runId: "r1", taskId: "t1", adapter: "claude_code", profileId: "claude-profile", sessionName: "実装",
  workspace: { kind: "worktree", id: "wt1" }, changedFiles: 2, text: "引き継ぎメモ", live: true,
};

describe("引き継ぎ先のCLI", () => {
  it("同じCLIならエージェント・タスク・作業場所・名前を引き継ぎ、編集したメモを送る", () => {
    expect(continuationRequest(draft, "claude_code", "編集したメモ")).toEqual({
      taskId: "t1", adapter: "claude_code", profileId: "claude-profile", firstMessage: "編集したメモ",
      sessionName: "実装", workspace: { kind: "worktree", id: "wt1" },
    });
  });

  it("Codexへ切り替えるときもタスクと作業場所は同じで、Claudeのエージェントは渡さない", () => {
    const request = continuationRequest(draft, "codex", draft.text);
    expect(request.adapter).toBe("codex");
    expect(request.profileId).toBeNull();
    expect(request.taskId).toBe(draft.taskId);
    expect(request.workspace).toEqual(draft.workspace);
    expect(request.firstMessage).toBe(draft.text);
  });

  it("エージェントなしはnullを明示し、タスクの既定のエージェントに戻さない", () => {
    expect(continuationRequest({ ...draft, profileId: null }, "claude_code", "メモ")).toHaveProperty("profileId", null);
    expect(continuationRequest({ ...draft, adapter: "codex", profileId: "codex-profile" }, "claude_code", "メモ")).toHaveProperty("profileId", null);
  });
});
