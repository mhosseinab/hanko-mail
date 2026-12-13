// The sample backend: the design's content in memory, used when the interface
// runs in a plain browser (pnpm dev) instead of inside the desktop app.
import type { Backend } from "../index";
import { ai } from "./ai";
import { compose } from "./compose";
import { filesApi } from "./files";
import { mail } from "./mail";
import { meaningApi } from "./meaning";
import { system } from "./system";

export const sampleBackend: Backend = { ...system, ...mail, ...compose, ...ai, ...filesApi, ...meaningApi };
