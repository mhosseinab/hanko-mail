// @vitest-environment jsdom
// The right-click menu of a folded sender row acts on all of the sender's messages.
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import { useApp } from "../../state";
import type { MessageSummary } from "../../types";
import { RowMenu } from "./RowMenu";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

describe("RowMenu", () => {
  it("deletes every message of a folded row, not only the newest", () => {
    const deleteMessages = vi.fn(async () => {});
    useApp.setState({ selected: [1], deleteMessages });
    const m = { id: 1, fromAddress: "news@a.example", unread: false, flagged: false, pinned: false } as unknown as MessageSummary;
    const container = document.createElement("div");
    document.body.append(container);
    const root = createRoot(container);
    act(() => root.render(<RowMenu m={m} ids={[1, 3]} at={{ x: 0, y: 0 }} onClose={() => {}} />));
    const del = [...document.querySelectorAll("[role=menuitem]")].find((e) => e.textContent?.includes("Delete")) as HTMLElement;
    act(() => del.click());
    act(() => useApp.getState().answerConfirm(true));
    expect(deleteMessages).toHaveBeenCalledWith([1, 3]);
    act(() => root.unmount());
  });
});
