// Clicking a new-mail notification opens that message in the mail view.
import { expect, it, vi } from "vitest";
import { backend } from "../backend";
import { ALL_INBOXES, createAppStore } from "./index";

it("a clicked notification opens its message in All inboxes, from the calendar too", () => {
  let opened: (id: number) => void = () => {};
  vi.spyOn(backend, "onNoticeOpened").mockImplementation((listener) => ((opened = listener), () => {}));
  const store = createAppStore();
  const selectMessage = vi.fn(async () => {});
  store.setState({ selectMessage, view: "calendar" });
  store.getState().listen();
  opened(42);
  expect(store.getState().view).toBe("mail");
  expect(store.getState().folderId).toBe(ALL_INBOXES);
  expect(selectMessage).toHaveBeenCalledWith(42);
});
