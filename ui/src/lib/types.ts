// Rust tarafidagi (core/) serde tuzilmalari bilan mos

export type Folder = "inbox" | "drafts" | "sent" | "archive" | "trash";
export type Security = "tls" | "starttls" | "plain";

export interface Server {
  host: string;
  port: number;
  security: Security;
}

export interface Account {
  email: string;
  name: string;
  username: string;
  imap: Server;
  smtp: Server;
  saveSentCopy: boolean;
}

export type Hint =
  | { kind: "appPassword"; provider: string; url: string }
  | { kind: "oAuthOnly"; provider: string };

export interface Discovery {
  imap: Server;
  smtp: Server;
  username: string;
  saveSentCopy: boolean;
  source: "known" | "ispdb" | "autoconfig" | "guess";
  hint: Hint | null;
}

export interface NewAccount {
  email: string;
  name: string;
  password: string;
  manual?: { username: string; imap: Server; smtp: Server; saveSentCopy: boolean };
}

export interface Addr {
  name: string | null;
  email: string;
}

export interface Summary {
  uid: number;
  folder: Folder;
  from: Addr | null;
  to: Addr[];
  subject: string;
  date: string;
  seen: boolean;
  messageId: string | null;
}

/** Qidiruv natijasi; so'z xat matnida topilgan bo'lsa, o'sha joydan parcha bilan */
export interface Hit extends Summary {
  snippet: string | null;
}

export interface FullMessage extends Summary {
  cc: Addr[];
  bcc: Addr[];
  replyTo: Addr[];
  inReplyTo: string | null;
  text: string;
  html: string | null;
  attachments: { index: number; name: string; size: number }[];
}

export type AttachmentSource =
  | { kind: "file"; id: number }
  | { kind: "message"; folder: Folder; uid: number; index: number };

export interface OutgoingFile {
  name: string;
  size: number;
  source: AttachmentSource;
}

export interface Outgoing {
  to: string[];
  cc?: string[];
  bcc?: string[];
  subject: string;
  body: string;
  inReplyTo?: string | null;
  attachments?: AttachmentSource[];
}

export interface ComposeInit {
  to: string[];
  cc?: string[];
  bcc?: string[];
  subject: string;
  body: string;
  attachments?: OutgoingFile[];
  inReplyTo?: string | null;
  draftUid?: number | null;
  /** Muharrir ustida ko'rsatiladigan ogohlantirish */
  notice?: string;
}

export type View =
  | { kind: "list" }
  | { kind: "read"; folder: Folder; uid: number }
  | { kind: "compose"; init: ComposeInit };

export const FOLDERS: { id: Folder; label: string }[] = [
  { id: "inbox", label: "Inbox" },
  { id: "drafts", label: "Drafts" },
  { id: "sent", label: "Sent" },
  { id: "archive", label: "Archive" },
  { id: "trash", label: "Trash" },
];

export const addrLabel = (a: Addr | null | undefined) => (a ? a.name || a.email : "");

// Vergul kabi maxsus belgili ismlar RFC 5322 bo'yicha qo'shtirnoqqa olinadi, aks holda manzil o'qilmaydi
const quoteName = (n: string) => (/[()<>[\]:;@\\,."]/.test(n) ? `"${n.replace(/(["\\])/g, "\\$1")}"` : n);
export const addrFull = (a: Addr) => (a.name ? `${quoteName(a.name)} <${a.email}>` : a.email);

/** Kimdan/kimga — xat ustida ko'rsatilmaydi, mavzu tooltip'ida turadi */
export const peopleTip = (m: Summary & Partial<Pick<FullMessage, "cc" | "bcc">>) => {
  const line = (label: string, l: Addr[] = []) => l.length > 0 && `${label}: ${l.map(addrFull).join(", ")}`;
  return [line("From", m.from ? [m.from] : []), line("To", m.to), line("Cc", m.cc), line("Bcc", m.bcc)]
    .filter(Boolean)
    .join("\n");
};

/** Xatning biriktirmalarini yangi xatga ulash (serverdagi nusxasidan olinadi) */
export const filesOf = (m: FullMessage): OutgoingFile[] =>
  m.attachments.map((a) => ({
    name: a.name,
    size: a.size,
    source: { kind: "message", folder: m.folder, uid: m.uid, index: a.index },
  }));
