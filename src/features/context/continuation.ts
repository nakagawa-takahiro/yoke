// 引き継ぎ先のCLIを変えるときは、元のCLI専用のエージェントを持ち越さない。
export type ContinuationAdapter = "claude_code" | "codex";

export interface HandoffDraft {
  runId: string;
  taskId: string;
  adapter: ContinuationAdapter;
  profileId: string | null;
  sessionName: string | null;
  workspace: Record<string, unknown> | null;
  changedFiles: number;
  text: string;
  live: boolean;
}

export function continuationRequest(draft: HandoffDraft, adapter: ContinuationAdapter, text: string) {
  return {
    taskId: draft.taskId,
    adapter,
    // null を明示し、タスクに保存された別CLIのエージェントへのフォールバックも防ぐ。
    profileId: adapter === draft.adapter ? draft.profileId : null,
    firstMessage: text,
    sessionName: draft.sessionName,
    ...(draft.workspace ? { workspace: draft.workspace } : {}),
  };
}
