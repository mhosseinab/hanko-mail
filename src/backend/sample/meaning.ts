// Search by meaning in the sample backend: no model and no network. Downloading and indexing take a few ticks.
import { isOnThisComputer } from "../../lib/servers";
import type { MeaningModel, MeaningServer, MeaningStatus, MessageDetail } from "../../types";
import type { MeaningApi } from "../meaning";
import { messages } from "./data";
import { settings } from "./state";

type ModelId = MeaningModel["id"];
const MODELS: Omit<MeaningModel, "here">[] = [
  { id: "basic", bytes: 30_900_000, languages: "english", licence: "MIT", recommended: false },
  { id: "standard", bytes: 135_429_554, languages: "many", licence: "MIT", recommended: true },
  { id: "advanced", bytes: 578_900_000, languages: "many", licence: "MIT", recommended: false },
];
const bytesOf = (id: string | null) => MODELS.find((m) => m.id === id)?.bytes ?? 0;
const INDEX_BYTES = 4_200_000;
const [TICK, STEPS] = [300, 5];

interface Saved extends MeaningServer {
  hasKey: boolean;
  filesAgreed: boolean;
}
interface Inner {
  state: MeaningStatus["state"];
  model: ModelId | "server" | null;
  next: ModelId | "server" | null;
  /** The models on this computer. */
  here: ModelId[];
  /** Steps done of the download and of the index, up to STEPS. */
  downloaded: number;
  indexed: number;
  /** The index of `model` is complete, so it is used. */
  built: boolean;
  error: string | null;
  slow: boolean;
  server: Saved | null;
  /** The server in use while another one is being built. */
  before: Saved | null;
}
const OFF: Inner = { state: "off", model: null, next: null, here: [], downloaded: 0, indexed: 0, built: false, error: null, slow: false, server: null, before: null };
const READY: Inner = { ...OFF, state: "ready", model: "standard", here: ["standard"], downloaded: STEPS, indexed: STEPS, built: true };
const SAVED: Saved = { address: "https://vectors.example/v1", model: "small-embedding", hasKey: true, filesAgreed: false };

/** Every state the engine can be in, by name. */
export const SCENES = {
  off: OFF,
  /** Off, with the model and the index kept. */
  chosen: { ...READY, state: "off" },
  downloading: { ...OFF, state: "downloading", model: "standard", downloaded: 2 },
  indexing: { ...READY, state: "indexing", indexed: 2, built: false },
  paused: { ...OFF, state: "paused", model: "server", server: SAVED, indexed: 3, error: "vectors.example asks to wait. Indexing goes on later." },
  ready: READY,
  /** The file was damaged and deleted; switching on asks for the download again. */
  failed: { ...OFF, state: "failed", model: "standard", error: "The downloaded file was damaged, so it was deleted." },
  refused: { ...OFF, state: "failed", model: "server", server: SAVED, error: "vectors.example refused the key." },
  /** The old model answers until the new index is complete. */
  changing: { ...READY, state: "indexing", model: "basic", next: "advanced", here: ["basic", "advanced"], indexed: 2 },
  server: { ...READY, model: "server", here: [], server: SAVED },
  slow: { ...READY, state: "indexing", model: "advanced", here: ["advanced"], indexed: 1, built: false, slow: true },
} satisfies Record<string, Inner>;
export type MeaningScene = keyof typeof SCENES;

const asked = typeof location === "undefined" ? null : new URLSearchParams(location.search).get("meaning");
let now: Inner = asked && Object.hasOwn(SCENES, asked) ? SCENES[asked as MeaningScene] : OFF;
let timer: ReturnType<typeof setTimeout> | undefined;
const listeners = new Set<(status: MeaningStatus) => void>();

const hostOf = (s: MeaningServer | null) => (s ? new URL(s.address).hostname : null);
function status(): MeaningStatus {
  const { state, model, next, here, downloaded, indexed, built, error, slow } = now;
  const size = bytesOf(next ?? model);
  const vectorsHere = built || indexed > 0;
  return {
    state, model, next, error, vectorsHere, slowProcessor: slow,
    modelHere: here.some((id) => id === model),
    downloadBytes: state === "downloading" ? size : 0, downloaded: state === "downloading" ? Math.round((size * downloaded) / STEPS) : 0,
    indexed: Math.round((messages.length * indexed) / STEPS), total: model ? messages.length : 0,
    diskBytes: here.reduce((sum, id) => sum + bytesOf(id), 0) + (vectorsHere ? INDEX_BYTES : 0),
    server: model === "server" ? hostOf(now.before ?? now.server) : null,
    filesAgreed: model === "server" && !!(now.before ?? now.server)?.filesAgreed,
  };
}
function put(patch: Partial<Inner>): MeaningStatus {
  clearTimeout(timer);
  now = { ...now, ...patch };
  const told = status();
  listeners.forEach((l) => l(told));
  return told;
}

/** Puts search by meaning in a state and leaves it there, for a test or a screen. In the preview, "?meaning=ready" starts in it. */
export const showMeaning = (scene: MeaningScene) => void put(SCENES[scene]);

const later = (step: () => void) => void (timer = setTimeout(step, TICK));
function index(indexed = 0): MeaningStatus {
  const told = put({ state: "indexing", indexed, error: null });
  later(() => {
    if (indexed + 1 < STEPS) return void index(indexed + 1);
    const model = now.next ?? now.model;
    put({ state: "ready", model, next: null, before: null, here: now.here.filter((id) => id === model), indexed: STEPS, built: true });
  });
  return told;
}
function download(id: ModelId, downloaded = 0): MeaningStatus {
  const told = put({ state: "downloading", downloaded, error: null });
  later(() => {
    if (downloaded + 1 < STEPS) return void download(id, downloaded + 1);
    now = { ...now, here: [...now.here, id], downloaded: STEPS };
    index();
  });
  return told;
}
/** A change that is not finished is given up: the model in use stays, the new one is deleted. */
const given = (): Partial<Inner> => (now.next ? { next: null, server: now.before ?? now.server, before: null, here: now.here.filter((id) => id === now.model), indexed: STEPS } : {});

const readsFiles = () => settings.get("ai_files") === "on";
const asksMail = () => settings.get("ai_consent") === "yes" && settings.get("ai_ask") !== "off";
const needsAi = () => {
  if (!asksMail()) throw "Switch on the AI features and the questions about your mail first.";
};
function checked({ address }: MeaningServer): void {
  if (!URL.canParse(address)) throw "Enter the address of the server.";
  const { protocol, hostname } = new URL(address);
  if (protocol !== "https:" && !(protocol === "http:" && isOnThisComputer(hostname))) throw "The address must start with https://.";
}
const keyFor = (address: string, key: string | null) => !!key || (now.server?.address === address && now.server.hasKey);

export const meaningApi: MeaningApi = {
  meaningStatus: async () => status(),
  meaningModels: async () => MODELS.map((m) => ({ ...m, here: now.here.includes(m.id) })),
  meaningServer: async () => now.server && { address: now.server.address, model: now.server.model, hasKey: now.server.hasKey },
  meaningTestServer: async (server, key) => {
    checked(server);
    if (!keyFor(server.address, key) && !isOnThisComputer(new URL(server.address).hostname)) throw "Enter the key for this server.";
    return { dimensions: 1536 };
  },
  meaningServerEstimate: async () => ({ messages: messages.length, tokens: messages.length * (readsFiles() ? 350 : 320) }),
  meaningChoose: async (choice) => {
    needsAi();
    let server = now.server;
    if (choice.kind === "server") {
      checked(choice);
      if (!choice.agreed) throw "This server may be used only after you agreed to it.";
      server = { address: choice.address, model: choice.model, hasKey: keyFor(choice.address, choice.key), filesAgreed: readsFiles() };
    }
    const id = choice.kind === "local" ? choice.id : "server";
    const same = now.model === id && (id !== "server" || (now.server?.address === server?.address && now.server?.model === server?.model));
    if (now.built && same) return put({ ...given(), server, state: "ready", error: null });
    now = { ...now, ...given() };
    now = now.built ? { ...now, next: id, before: now.server, server } : { ...now, model: id, server, here: now.here.filter((m) => m === id) };
    return id === "server" || now.here.includes(id) ? index() : download(id);
  },
  meaningOn: async () => {
    needsAi();
    if (!now.model) throw "Choose a model first.";
    if (now.model !== "server" && !now.here.includes(now.model)) throw "The model is not on this computer.";
    return now.built ? put({ state: "ready", error: null }) : index();
  },
  meaningOff: async () => put({ ...given(), state: "off", error: null }),
  meaningReset: async () => {
    const cleared = { ...given(), built: false, indexed: 0 };
    if (now.state === "off") return put(cleared);
    now = { ...now, ...cleared };
    return index();
  },
  meaningRemove: async () => {
    if (now.state !== "off") throw "Switch search by meaning off first.";
    return put(OFF);
  },
  meaningCancelDownload: async () => (now.next ? put({ ...given(), state: "ready" }) : now.state === "downloading" ? put({ ...OFF, server: now.server }) : status()),
  meaningFilesAgreed: async () => {
    const used = now.before ?? now.server;
    if (now.model !== "server" || !used) throw "No server is used for search by meaning.";
    const agreed = { ...used, filesAgreed: true };
    now = now.before ? { ...now, before: agreed } : { ...now, server: agreed };
    const told = status();
    listeners.forEach((l) => l(told));
    return told;
  },
  onMeaningProgress: (listener) => {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  },
};

/** What lies near a question in meaning though it shares no word with it, by subject. */
const NEAR: [RegExp, string[]][] = [[/\btenancy\b/i, ["Office lease papers", "The page you signed", "Keys for the new place"]]];
/** A question the model fails on, so that the words can be seen to answer alone. */
const FAILS = /\bparking\b/i;

/** The messages a question is near to, or why that could not be told. Nothing while off or before the first part is indexed. */
export function near(question: string): { is: (m: MessageDetail) => boolean; failed: string | null } {
  const none = (failed: string | null) => ({ is: () => false, failed });
  if (now.state === "off" || !asksMail()) return none(null);
  if (now.state === "failed") return none(now.error && now.error.replace(/\.$/, ""));
  if (!now.built && !now.indexed) return none(null);
  if (FAILS.test(question)) return none("The model for search by meaning gave no answer");
  const subjects = NEAR.filter(([asks]) => asks.test(question)).flatMap(([, s]) => s);
  return { is: (m) => subjects.includes(m.subject), failed: null };
}
