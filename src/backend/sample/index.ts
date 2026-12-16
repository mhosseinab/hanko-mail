// The sample backend: the design's content in memory, used when the interface
// runs in a plain browser (pnpm dev) instead of inside the desktop app.
import type { Backend } from "../index";
import { ai } from "./ai";
import { calendar } from "./calendar";
import { calendarConnect } from "./calendarConnect";
import { compose } from "./compose";
import { filesApi } from "./files";
import { followUps } from "./followUps";
import { suggestions } from "./suggestions";
import { deadlines } from "./deadlines";
import { kinds } from "./kinds";
import { screening } from "./screening";
import { sendTo } from "./sendTo";
import { mail } from "./mail";
import { system } from "./system";

// calendarConnect's oauthCancelSignIn also cancels a calendar's browser wait, so it comes last.
export const sampleBackend: Backend = { ...system, ...mail, ...compose, ...followUps, ...suggestions, ...deadlines, ...kinds, ...screening, ...sendTo, ...ai, ...filesApi, ...calendar, ...calendarConnect };
