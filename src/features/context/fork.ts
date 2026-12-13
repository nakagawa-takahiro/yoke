import { continuationRequest, type ContinuationAdapter, type HandoffDraft } from "./continuation";

export interface ForkDraft extends Omit<HandoffDraft, "live" | "changedFiles"> {
  itemId: string;
  omittedMessages: number;
  truncatedMessages: number;
  imagesOmitted: number;
  olderSkipped: boolean;
  located: "exact" | "estimated" | "demo";
}

export const FIRST_MESSAGE_MAX = 20_000;
export const messageChars = (text: string) => Array.from(text).length;

export function forkRequest(draft: ForkDraft, adapter: ContinuationAdapter, text: string) {
  return {
    ...continuationRequest({ ...draft, live: false, changedFiles: 0 }, adapter, text),
    forkSource: { runId: draft.runId, itemId: draft.itemId },
  };
}
