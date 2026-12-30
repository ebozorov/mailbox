import { useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { api } from "../lib/api";
import { formatSize } from "../lib/format";
import type { ComposeInit, Outgoing, OutgoingFile } from "../lib/types";

interface Props {
  init: ComposeInit;
  onSent: () => void;
  onClose: () => void;
  onDraftSaved: () => void;
}

const looksLikeEmail = (s: string) => /^[^@\s<>]+@[^@\s<>]+\.[^@\s<>]+$/.test(s.replace(/^.*<(.+)>\s*$/, "$1").trim());

const withInput = (list: string[], input: string) => (input.trim() ? [...list, input.trim()] : list);

interface RecipientsProps {
  id: string;
  label: string;
  list: string[];
  setList: (l: string[]) => void;
  input: string;
  setInput: (s: string) => void;
  autoFocus?: boolean;
  children?: ReactNode;
}

function Recipients({ id, label, list, setList, input, setInput, autoFocus, children }: RecipientsProps) {
  const commit = () => {
    const v = input.trim().replace(/,$/, "");
    if (v && !list.includes(v)) setList([...list, v]);
    setInput("");
  };

  const onKey = (e: KeyboardEvent<HTMLInputElement>) => {
    if ((e.key === "Enter" || e.key === "," || e.key === "Tab") && input.trim()) {
      e.preventDefault();
      commit();
    } else if (e.key === "Backspace" && !input && list.length) {
      setList(list.slice(0, -1));
    }
  };

  return (
    <div className="field">
      <label htmlFor={id}>{label}:</label>
      {list.map((r) => (
        <span key={r} className={"chip" + (looksLikeEmail(r) ? "" : " chip--bad")} title={looksLikeEmail(r) ? r : "Invalid address"}>
          {r}
          <button type="button" className="chip__x" aria-label={`Remove ${r}`} onClick={() => setList(list.filter((x) => x !== r))}>
            ×
          </button>
        </span>
      ))}
      <input
        id={id}
        className="field__input"
        value={input}
        autoFocus={autoFocus}
        onChange={(e) => setInput(e.target.value)}
        onKeyDown={onKey}
        onBlur={commit}
      />
      {children}
    </div>
  );
}

export default function Compose({ init, onSent, onClose, onDraftSaved }: Props) {
  const [to, setTo] = useState<string[]>(init.to);
  const [toInput, setToInput] = useState("");
  const [cc, setCc] = useState<string[]>(init.cc ?? []);
  const [ccInput, setCcInput] = useState("");
  const [bcc, setBcc] = useState<string[]>(init.bcc ?? []);
  const [bccInput, setBccInput] = useState("");
  const [showCc, setShowCc] = useState(!!(init.cc?.length || init.bcc?.length));
  const [files, setFiles] = useState<OutgoingFile[]>(init.attachments ?? []);
  const [subject, setSubject] = useState(init.subject);
  const [body, setBody] = useState(init.body);
  const [draftUid, setDraftUid] = useState<number | null>(init.draftUid ?? null);
  const [status, setStatus] = useState<null | "sending" | "saving">(null);
  const [error, setError] = useState<string | null>(null);
  const [savedNote, setSavedNote] = useState(false);
  const bodyRef = useRef<HTMLTextAreaElement>(null);

  const allTo = withInput(to, toInput);
  const allCc = withInput(cc, ccInput);
  const allBcc = withInput(bcc, bccInput);
  const recipients = [...allTo, ...allCc, ...allBcc];
  const invalid = recipients.filter((r) => !looksLikeEmail(r));
  const canSend = recipients.length > 0 && invalid.length === 0 && !status;

  const mail = (): Outgoing => ({
    to: allTo,
    cc: allCc,
    bcc: allBcc,
    subject,
    body,
    inReplyTo: init.inReplyTo ?? null,
    attachments: files.map((f) => f.source),
  });

  const attach = async () => {
    setError(null);
    try {
      const picked = await api.pickFiles();
      setFiles((f) => [...f, ...picked]);
    } catch (e) {
      setError(String((e as Error)?.message ?? e));
    }
  };

  const send = async () => {
    if (!canSend) return;
    setStatus("sending");
    setError(null);
    try {
      await api.send(mail(), draftUid);
      onSent();
    } catch (e) {
      setError(String((e as Error)?.message ?? e));
      setStatus(null);
    }
  };

  const saveDraft = async () => {
    if (status) return;
    setStatus("saving");
    setError(null);
    try {
      const uid = await api.saveDraft(mail(), draftUid);
      setDraftUid(uid);
      // Eski qoralama o'chdi — biriktirmalarni endi yangisidan olamiz (tartibi bir xil)
      if (uid != null) {
        setFiles(files.map((f, index) => ({ ...f, source: { kind: "message", folder: "drafts", uid, index } })));
      }
      setSavedNote(true);
      setTimeout(() => setSavedNote(false), 2000);
      onDraftSaved();
    } catch (e) {
      setError(String((e as Error)?.message ?? e));
    } finally {
      setStatus(null);
    }
  };

  return (
    <form
      className="compose"
      onSubmit={(e) => {
        e.preventDefault();
        send();
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
          e.preventDefault();
          send();
        }
      }}
    >
      {init.notice && <p className="note note--warn">{init.notice}</p>}

      <Recipients id="to" label="To" list={to} setList={setTo} input={toInput} setInput={setToInput} autoFocus={!init.to.length}>
        {!showCc && <button type="button" className="link" onClick={() => setShowCc(true)}>Cc/Bcc</button>}
      </Recipients>
      {showCc && (
        <>
          <Recipients id="cc" label="Cc" list={cc} setList={setCc} input={ccInput} setInput={setCcInput} />
          <Recipients id="bcc" label="Bcc" list={bcc} setList={setBcc} input={bccInput} setInput={setBccInput} />
        </>
      )}

      <div className="field">
        <label htmlFor="subject">Subject:</label>
        <input id="subject" className="field__input field__input--strong" value={subject} onChange={(e) => setSubject(e.target.value)} />
      </div>

      <textarea
        ref={bodyRef}
        className="compose__body"
        value={body}
        autoFocus={init.to.length > 0}
        onChange={(e) => setBody(e.target.value)}
      />

      {files.length > 0 && (
        <div className="attachments">
          {files.map((f, i) => (
            <span key={i} className="chip chip--file">
              {f.name} · {formatSize(f.size)}
              <button
                type="button"
                className="chip__x"
                aria-label={`Remove ${f.name}`}
                disabled={!!status}
                onClick={() => setFiles(files.filter((_, j) => j !== i))}
              >
                ×
              </button>
            </span>
          ))}
        </div>
      )}

      {error && <p className="note note--error" role="alert">{error}</p>}

      <div className="actions">
        <button type="submit" className="btn btn--primary btn--lg" disabled={!canSend}>
          {status === "sending" ? "Sending…" : "Send"}
        </button>
        <button type="button" className="btn" onClick={attach} disabled={!!status}>Attach</button>
        <button type="button" className="btn" onClick={saveDraft} disabled={!!status}>
          {status === "saving" ? "Saving…" : savedNote ? "Saved ✓" : "Save draft"}
        </button>
        <button type="button" className="btn btn--ghost" onClick={onClose} disabled={status === "sending"}>
          Discard
        </button>
      </div>
    </form>
  );
}
