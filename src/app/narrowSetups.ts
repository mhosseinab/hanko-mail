// The store state of the narrow frames that need their own (sample mode only).
import { useApp } from "../state";

/** All inboxes in a narrow window, nothing open. */
export function narrowInboxState() {
  useApp.setState({ folderId: -1, messageId: null, detail: null });
}

/** The calendar in a narrow window, opened on month view: the window shows the agenda instead. */
export function narrowCalendarState() {
  useApp.setState({ view: "calendar", calendarMode: "month" });
}

/** Lena's conversation in a narrow window. */
export function narrowReadState() {
  useApp.setState({ folderId: -1 });
  void useApp.getState().selectMessage(1);
}

/** The reply to Lena as the narrow frame writes it. */
export function narrowComposeState(): Promise<void> {
  useApp.setState({ folderId: -1 });
  return useApp
    .getState()
    .selectMessage(1)
    .then(async () => {
      const st = useApp.getState();
      st.openReply(false);
      const d = useApp.getState().draft!;
      const html = "<p>Hi Lena,</p><p>I’ll review the three open items on Friday morning and send my sign-off before 15:00.</p><p>Thanks,<br>Alex</p>";
      const id = await st.saveDraft({ ...d, html });
      useApp.setState((x) => ({ draft: { ...d, html, id }, draftSaved: true, composeFocus: false, composeSeq: x.composeSeq + 1 }));
    });
}
