import { describe, expect, it } from "vitest";
import { forkRequest, messageChars, type ForkDraft } from "./fork";

const draft: ForkDraft = {
  runId: "source", itemId: "a2-0", taskId: "task", adapter: "claude_code", profileId: "claude-profile",
  sessionName: "分岐", workspace: { kind: "unit", id: "u1" }, text: "選択地点まで",
  omittedMessages: 0, truncatedMessages: 0, imagesOmitted: 0, olderSkipped: false, located: "exact",
};

describe("会話の途中から分岐", () => {
  it("分岐点と編集したテキストを送り、同じタスク・作業場所で新しく起動する", () => {
    const request = forkRequest(draft, "claude_code", "編集した会話\n別の方針で進めて");
    expect(request).toEqual({
      taskId: "task", adapter: "claude_code", profileId: "claude-profile", sessionName: "分岐",
      workspace: { kind: "unit", id: "u1" }, firstMessage: "編集した会話\n別の方針で進めて",
      forkSource: { runId: "source", itemId: "a2-0" },
    });
    expect(request).not.toHaveProperty("resumeSessionId");
  });

  it("CLIを変える分岐では、元のCLI専用のエージェントを渡さない", () => {
    expect(forkRequest(draft, "codex", draft.text)).toMatchObject({ adapter: "codex", profileId: null });
    expect(forkRequest({ ...draft, adapter: "codex" }, "claude_code", draft.text).profileId).toBeNull();
  });

  it("Rustと同じUnicodeコードポイント数で上限を判定する", () => {
    expect(messageChars("分岐😀\n")).toBe(4);
  });
});
