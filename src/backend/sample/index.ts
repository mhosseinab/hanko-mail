// The sample backend: the design's content in memory, used when the interface
// runs in a plain browser (pnpm dev) instead of inside the desktop app.
import type { Backend } from "../index";
import { ai } from "./ai";
import { calendar } from "./calendar";
import { calendarConnect } from "./calendarConnect";
import { compose } from "./compose";
import { filesApi } from "./files";
import { followUps } from "./followUps";
import { deadlines } from "./deadlines";
import { mail } from "./mail";
import { system } from "./system";

// calendarConnect's oauthCancelSignIn also cancels a calendar's browser wait, so it comes last.
export const sampleBackend: Backend = { ...system, ...mail, ...compose, ...followUps, ...deadlines, ...ai, ...filesApi, ...calendar, ...calendarConnect };
