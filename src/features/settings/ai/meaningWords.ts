// Search by meaning in words: the names of the models, sizes, and what each question says before
// something is downloaded, sent or deleted. Nothing about tokens or a charge for a server on this computer.
import { isOnThisComputer } from "../../../lib/servers";
import type { Fact } from "../../../patterns/FactsDialog";
import type { MeaningEstimate, MeaningModel, MeaningProposal, MeaningStatus } from "../../../types";

interface Question {
  title: string;
  intro?: string;
  facts: Fact[];
  confirm: string;
}

const NAMES: Record<string, string> = { basic: "Basic", standard: "Standard", advanced: "Most advanced" };
export const modelName = (id: string | null) => NAMES[id ?? ""] ?? "The model";
export const languagesOf = (m: MeaningModel | undefined) => (m?.languages === "english" ? "English only" : "Many languages");

export const count = (n: number) => n.toLocaleString("en-US");
const messages = (n: number) => `${count(n)} ${n === 1 ? "message" : "messages"}`;
export const megabytes = (bytes: number) => (bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(bytes / 1e6))} MB`);
export const tokens = (n: number) => (n >= 1e6 ? `${n >= 1e7 ? Math.round(n / 1e6) : (n / 1e6).toFixed(1)} million` : count(n >= 1000 ? Math.round(n / 1000) * 1000 : n));

export const hostOf = (address: string) => (URL.canParse(address) ? new URL(address).host : address);
/** A server on this computer, by its host with or without a port. */
export const hereHost = (host: string) => isOnThisComputer(host) || (URL.canParse(`http://${host}`) && isOnThisComputer(new URL(`http://${host}`).hostname));

/** What works now and goes on until the new choice is ready; null when nothing does. */
const inUse = (m: MeaningStatus) => (m.state === "off" || !(m.model === "server" ? m.state !== "failed" || !!m.next : m.modelHere) ? null : m.model === "server" ? (m.server ?? "The server") : modelName(m.model));

const HISTORY: Fact = { icon: "clock", text: "History shows one line a day for this, not every message." };
const READ = "“Let the AI read attached files”";

/** What is asked before a model or a server is used. */
export function chooseQuestion({ choice, estimate }: { choice: MeaningProposal; estimate: MeaningEstimate | null }, m: MeaningStatus, models: MeaningModel[], files: boolean): Question {
  if (choice.kind === "server") return serverQuestion(hostOf(choice.address), estimate, files);
  const name = modelName(choice.id);
  const model = models.find((x) => x.id === choice.id);
  const size = megabytes(model?.bytes ?? 0);
  const old = inUse(m);
  const get = model?.here ? `Nothing is downloaded. ${name} is already on this computer, and your mail is not sent.` : `${size}, from huggingface.co. It is kept on this computer, and your mail is not sent.`;
  const heavy = choice.id === "advanced" ? "On a large mailbox this takes hours. It uses about 1.2 GB of memory while it works." : "HankoMail reads through your mail in the background.";
  if (old)
    return {
      title: `Change to ${name}?`,
      intro: `All your mail is prepared again for it. ${old} keeps working until that is done.`,
      facts: [
        { icon: "database", text: get },
        { icon: "clock", text: heavy },
        m.model === "server" ? { icon: "shield-check", text: `When ${name} is ready, nothing is sent to ${old} any more.` } : { icon: "trash", text: `When ${name} is ready, ${old} is deleted.` },
      ],
      confirm: model?.here ? "Change" : "Download and change",
    };
  if (model?.here) return { title: `Use ${name}?`, facts: [{ icon: "database", text: get }, { icon: "clock", text: heavy }], confirm: "Use it" };
  return {
    title: `Download ${name}?`,
    facts: [
      { icon: "database", text: `${size}, from huggingface.co.` },
      { icon: "shield-check", text: "It is kept on this computer and does its work here. Your mail is not sent anywhere." },
      { icon: "clock", text: choice.id === "advanced" ? `After the download, HankoMail reads through your mail in the background. ${heavy}` : "After the download, HankoMail reads through your mail in the background." },
    ],
    confirm: "Download",
  };
}

function serverQuestion(host: string, e: MeaningEstimate | null, files: boolean): Question {
  const here = hereHost(host);
  const what = files ? "mail and attached files" : "mail";
  const counted = e ? `The text of ${messages(e.messages)}` : "The text of your mail";
  const attached: Fact = { icon: "paperclip", text: files ? `The text of attached files that can be read is included, because ${READ} is on.` : `Attached files are left out, because ${READ} is off.` };
  const intro = (who: string) => `To search by meaning, ${who} needs the text of your ${files ? "mail and files" : "mail"}, not only of the messages you ask about.`;
  if (here)
    return {
      title: `Give the text of your ${what} to a program on this computer?`,
      intro: intro(`the program at ${host}`),
      facts: [
        { icon: "mail", text: `${counted} goes to it in the background, and new mail as it arrives. Your questions go there too.` },
        { icon: "database", text: "It is a program on this computer. Nothing leaves the computer unless that program sends it on." },
        { icon: "shield-check", text: "Personal details are masked first. Mail you hold back is never given to it; it is found by its words only." },
        attached,
        HISTORY,
      ],
      confirm: "Agree and start",
    };
  return {
    title: `Send the text of your ${what} to ${host}?`,
    intro: intro("this server"),
    facts: [
      { icon: "mail", text: `${counted} is sent in the background, and new mail as it arrives. Your questions are sent there too.` },
      { icon: "shield-check", text: "Personal details are masked on this computer first. Mail you hold back is never sent; it is found by its words only." },
      attached,
      { icon: "info-circle", text: e ? `About ${tokens(e.tokens)} tokens. A token is a piece of a word; services count and charge by them. ${host} may charge you, and HankoMail does not know the price.` : `Counting how much would be sent… ${host} may charge you, and HankoMail does not know the price.` },
      HISTORY,
    ],
    confirm: "Agree and start",
  };
}

/** Deleting what was prepared and making it again. The estimate is for a server that is not on this computer. */
export function buildAgain(m: MeaningStatus, e: MeaningEstimate | null): Question {
  const host = m.model === "server" ? (m.server ?? "") : null;
  const here = host !== null && hereHost(host);
  const sent = `The text of ${messages(e?.messages ?? m.total)}`;
  return {
    title: "Prepare your mail again?",
    intro: "Use this when answers miss mail that should be found.",
    facts: [
      { icon: "refresh", text: `What was prepared from ${messages(m.indexed)} is deleted and made again in the background.` },
      ...(host === null ? [{ icon: "database", text: `Nothing is downloaded. ${modelName(m.model)} stays on this computer.` } as Fact]
        : here ? [{ icon: "mail", text: `${sent} goes to the program at ${host} again, masked.` } as Fact]
        : [{ icon: "mail", text: `${sent} is sent to ${host} again, masked.` }, { icon: "info-circle", text: e ? `About ${tokens(e.tokens)} tokens (pieces of words), which ${host} may charge for again.` : `${host} may charge for that again.` }] as Fact[]),
      { icon: "clock", text: "Until it is finished, some mail is found by its words only." },
    ],
    confirm: host === null || here ? "Build again" : "Send again",
  };
}

export function removeAll(m: MeaningStatus): Question {
  const what = m.model === "server" || !m.modelHere ? "What was prepared from your mail is deleted" : `${modelName(m.model)} and what was prepared from your mail are deleted`;
  return {
    title: "Remove search by meaning from this computer?",
    facts: [
      { icon: "trash", text: `${what}: ${megabytes(m.diskBytes)}. A saved key for a server is deleted too.` },
      { icon: "mail", text: "Your mail stays as it is. Ask Hanko finds it by its words." },
      { icon: "database", text: m.model === "server" ? "To use it again, you choose and agree again." : "To use it again, you download it again." },
    ],
    confirm: "Remove",
  };
}

const HELD: Fact = { icon: "shield-check", text: "Personal details are masked first. Files of mail you hold back are never sent." };

/** May the AI be sent parts of attached files? `server` searches by meaning and was not agreed to for files yet. */
export function readFiles(ai: string, server: string | null): Question {
  const told = server && (hereHost(server) ? `You search by meaning with the program at ${server}: the text of all your files that can be read is given to it too.` : `You search by meaning with ${server}: the text of all your files that can be read is sent there too, and it may charge for that.`);
  return {
    title: "Let the AI read attached files?",
    intro: "So far, attached files are found here but never sent. With this on, Ask Hanko can also answer from them.",
    facts: [
      { icon: "paperclip", text: `Only the parts of a file that fit your question go to ${ai}. A document you ask for can go whole.` },
      ...(told ? [{ icon: "send", text: told } as Fact] : []),
      HELD,
      { icon: "search", text: server ? "You see the parts used for an answer in the preview and in History." : "You see these parts in the preview and in History." },
    ],
    confirm: "Turn on",
  };
}

/** The AI may read attached files already; the server that searches by meaning was agreed to without them. */
export function filesForServer(server: string): Question {
  const here = hereHost(server);
  return {
    title: here ? `Give the text of attached files to the program at ${server}?` : `Send the text of attached files to ${server}?`,
    intro: `${READ} is on, but this server was agreed to for the text of your mail only.`,
    facts: [
      { icon: "paperclip", text: here ? "The text of all your files that can be read goes to it in the background, and new files as they arrive." : "The text of all your files that can be read is sent there in the background, and new files as they arrive." },
      HELD,
      ...(here ? [] : [{ icon: "info-circle", text: `${server} may charge you for that.` } as Fact]),
    ],
    confirm: "Turn on",
  };
}
