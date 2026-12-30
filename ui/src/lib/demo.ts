// Brauzerda (make web) ishlatiladigan soxta backend — haqiqiy serverga ulanmaydi
import type { Backend } from "./api";
import type { Account, AttachmentSource, Folder, FullMessage, Outgoing, OutgoingFile } from "./types";

const KEY = "mailbox:demo:3";
const ago = (h: number) => new Date(Date.now() - h * 3600_000).toISOString();
const me = { name: "Demo User", email: "demo@example.com" };

const account: Account = {
  email: me.email,
  name: me.name,
  username: me.email,
  imap: { host: "imap.example.com", port: 993, security: "tls" },
  smtp: { host: "smtp.example.com", port: 465, security: "tls" },
  saveSentCopy: true,
};

function msg(uid: number, folder: Folder, from: { name: string; email: string }, subject: string, text: string, h: number, seen: boolean, html: string | null = null): FullMessage {
  return {
    uid, folder, from, to: [me], cc: [], bcc: [], replyTo: [], inReplyTo: null, subject, text, html, date: ago(h), seen,
    messageId: `demo-${uid}@example.com`, attachments: [],
  };
}

const SEED: FullMessage[] = [
  msg(1, "inbox", { name: "Aziza Karimova", email: "aziza@example.com" }, "Weekly sync notes",
    "Hi!\n\nHere are the notes from today's sync. Let's finalize the roadmap by Friday.\n\nThanks,\nAziza", 2, false),
  msg(2, "inbox", { name: "Design Team", email: "design@example.com" }, "New mockups are ready",
    "The new minimal mockups are uploaded.", 26, true,
    "<h2 style='color:#2f5b45'>New mockups</h2><p>The new <b>minimal</b> mockups are uploaded. <a href='https://example.com'>Open them</a>.</p>"),
  { ...msg(3, "sent", me, "Re: Server migration", "Sounds good, let's do it on Sunday night.", 50, true), to: [{ name: "Bekzod", email: "bekzod@example.com" }] },
  {
    ...msg(4, "archive", { name: "Billing", email: "billing@example.com" }, "Your invoice for October", "Your invoice is attached. Thank you!", 480, true),
    attachments: [{ index: 0, name: "invoice-october.pdf", size: 84_213 }],
  },
];

interface State { signedIn: boolean; mails: FullMessage[]; nextUid: number }

function load(): State {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) return JSON.parse(raw) as State;
  } catch { /* yangidan boshlaymiz */ }
  return { signedIn: false, mails: SEED, nextUid: 100 };
}

let state = load();
const save = () => {
  try { localStorage.setItem(KEY, JSON.stringify(state)); } catch { /* xotirada qoladi */ }
};
const wait = (ms = 250) => new Promise((r) => setTimeout(r, ms));
const find = (folder: Folder, uid: number) => {
  const m = state.mails.find((x) => x.folder === folder && x.uid === uid);
  if (!m) throw new Error("Message not found");
  return m;
};
const toAddr = (s: string) => {
  const m = s.match(/^\s*(.*?)\s*<(.+)>\s*$/);
  return m ? { name: m[1].replace(/^"(.*)"$/, "$1") || null, email: m[2] } : { name: null, email: s.trim() };
};
// Demo'da faqat nom va hajm saqlanadi, fayl mazmuni emas
const picked: { name: string; size: number }[] = [];
const fileInfo = (s: AttachmentSource) => {
  const { name, size } = s.kind === "file" ? picked[s.id] : find(s.folder, s.uid).attachments[s.index];
  return { name, size };
};
const fromOutgoing = (out: Outgoing, folder: Folder): FullMessage => ({
  uid: state.nextUid++, folder, from: me, to: out.to.map(toAddr), cc: (out.cc ?? []).map(toAddr), bcc: (out.bcc ?? []).map(toAddr), replyTo: [], inReplyTo: out.inReplyTo ?? null, subject: out.subject,
  text: out.body, html: null, date: new Date().toISOString(), seen: true,
  messageId: null, attachments: (out.attachments ?? []).map((s, index) => ({ index, ...fileInfo(s) })),
});

// core/src/store.rs dagi qidiruvning soddalashtirilgan nusxasi
const fold = (s: string) => Array.from(s, (c) => ("ʻʼ‘’`".includes(c) ? "'" : c.toLowerCase()[0])).join("");
const snippet = (text: string, at: number) => {
  const start = Math.max(0, at - 30);
  return (start > 0 ? "…" : "") + text.slice(start, start + 120).trim().replace(/\s+/g, " ");
};

export const demoBackend: Backend = {
  demo: true,
  async getAccount() { return state.signedIn ? account : null; },
  async discover(email) {
    await wait();
    const domain = email.split("@")[1] ?? "example.com";
    return {
      imap: { host: `imap.${domain}`, port: 993, security: "tls" },
      smtp: { host: `smtp.${domain}`, port: 465, security: "tls" },
      username: email, saveSentCopy: true, source: "guess",
      hint: domain === "gmail.com" ? { kind: "appPassword", provider: "Google", url: "https://myaccount.google.com/apppasswords" } : null,
    };
  },
  async addAccount(input) {
    await wait(600);
    state.signedIn = true; save();
    return { ...account, email: input.email, name: input.name || account.name };
  },
  async removeAccount() { state = { signedIn: false, mails: SEED, nextUid: 100 }; save(); },
  async list(folder) {
    await wait(150);
    return state.mails.filter((m) => m.folder === folder).sort((a, b) => b.date.localeCompare(a.date));
  },
  async sync() { /* hammasi allaqachon lokal */ },
  async search(query) {
    const words = fold(query).split(/\s+/).filter(Boolean);
    if (!words.length) return [];
    return [...state.mails].sort((a, b) => b.date.localeCompare(a.date)).flatMap((m) => {
      const people = [m.from, ...m.to, ...m.cc, ...m.bcc].map((a) => (a ? `${a.name ?? ""}\n${a.email}` : ""));
      const head = fold([m.subject, ...people].join("\n"));
      const body = fold(m.text);
      if (!words.every((w) => head.includes(w) || body.includes(w))) return [];
      const inBody = words.find((w) => !head.includes(w));
      return [{ ...m, snippet: inBody ? snippet(m.text, body.indexOf(inBody)) : null }];
    });
  },
  async get(folder, uid) {
    await wait(150);
    const m = find(folder, uid);
    m.seen = true; save();
    return m;
  },
  async setSeen(folder, uid, seen) { find(folder, uid).seen = seen; save(); },
  async move(folder, uid, target) { find(folder, uid).folder = target; save(); },
  async remove(folder, uid) {
    const m = find(folder, uid);
    if (folder === "trash") state.mails = state.mails.filter((x) => x !== m);
    else m.folder = "trash";
    save();
  },
  async send(out, draftUid) {
    await wait(500);
    if (!out.to.length && !out.cc?.length && !out.bcc?.length) throw new Error("No recipients");
    const m = fromOutgoing(out, "sent");
    if (draftUid != null) state.mails = state.mails.filter((x) => !(x.folder === "drafts" && x.uid === draftUid));
    state.mails.push(m); save();
  },
  async saveDraft(out, draftUid) {
    const d = fromOutgoing(out, "drafts");
    if (draftUid != null) state.mails = state.mails.filter((x) => !(x.folder === "drafts" && x.uid === draftUid));
    state.mails.push(d); save();
    return d.uid;
  },
  pickFiles: () =>
    new Promise<OutgoingFile[]>((resolve) => {
      const input = document.createElement("input");
      input.type = "file";
      input.multiple = true;
      input.onchange = () =>
        resolve([...(input.files ?? [])].map(({ name, size }) => ({
          name, size, source: { kind: "file", id: picked.push({ name, size }) - 1 },
        })));
      input.oncancel = () => resolve([]);
      input.click();
    }),
  async saveAttachment() { throw new Error("Attachments can't be saved in the demo"); },
  async openUrl(url) { window.open(url, "_blank", "noopener"); },
};
