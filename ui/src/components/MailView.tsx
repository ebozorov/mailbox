import { useEffect, useRef, useState } from "react";
import { api } from "../lib/api";
import { formatDate, formatSize } from "../lib/format";
import { addrFull, addrLabel, type Folder, type FullMessage } from "../lib/types";
import { usePref } from "../lib/usePref";

interface Props {
  folder: Folder;
  uid: number;
  /** Yonma-yon ko'rinishda panel sarlavhasi papkaniki, mavzu shu yerda chiqadi */
  showSubject: boolean;
  onLoaded: (m: FullMessage) => void;
  onBack: () => void;
  canReplyAll: (m: FullMessage) => boolean;
  onReply: (m: FullMessage, all: boolean) => void;
  onForward: (m: FullMessage) => void;
  onArchive: (m: FullMessage) => void;
  onRestore: (m: FullMessage) => void;
  onDelete: (m: FullMessage) => void;
  onMarkUnread: (m: FullMessage) => void;
}

// Skriptlar, shriftlar va so'rovlar doim bloklanadi. Tashqi rasmlar (kuzatuv piksellari
// bo'lishi mumkin) faqat foydalanuvchi ruxsat bersa yuklanadi
const csp = (images: boolean) =>
  `default-src 'none'; img-src data:${images ? " https: http:" : ""}; style-src 'unsafe-inline'; font-src data:; form-action 'none'`;

const REMOTE_IMAGE = /(?:src|srcset|background)\s*=\s*["']?\s*https?:|url\(\s*(?:["']|&quot;|&#39;)?\s*https?:/i;

function HtmlBody({ html, images }: { html: string; images: boolean }) {
  const ref = useRef<HTMLIFrameElement>(null);
  const doc = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="${csp(images)}">
<meta name="referrer" content="no-referrer">
<style>body{margin:16px;font:15px/1.5 system-ui,sans-serif;color:#222;background:#fff;word-wrap:break-word}img{max-width:100%;height:auto}</style>
</head><body>${html}</body></html>`;

  const onLoad = () => {
    const d = ref.current?.contentDocument;
    if (!d) return;
    // sandbox yangi oyna ochishni bloklaydi — target="_blank" havolalar ham bosiladigan bo'lsin
    d.querySelectorAll("a[target], area[target], base[target]").forEach((a) => a.removeAttribute("target"));
    // Havolalarni ota sahifadan ushlaymiz. WebKitGTK'da bu hodisa kelmaydi —
    // u yerda desktop/src/lib.rs dagi external_links ishlaydi
    d.addEventListener("click", (e) => {
      const a = (e.target as Element | null)?.closest?.("a[href]");
      if (!a) return;
      e.preventDefault();
      const href = a.getAttribute("href") ?? "";
      if (/^(https?:|mailto:)/i.test(href)) api.openUrl(href);
    });
  };

  return <iframe ref={ref} className="html-body" title="Message" sandbox="allow-same-origin" srcDoc={doc} onLoad={onLoad} />;
}

export default function MailView(p: Props) {
  const [mail, setMail] = useState<FullMessage | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [mode, setMode] = useState<"html" | "text">("html");
  const [saving, setSaving] = useState<number | null>(null);
  const [saveNote, setSaveNote] = useState<{ error: boolean; text: string } | null>(null);
  const [imagePref, setImagePref] = usePref("remote-images", ["ask", "always"], "ask");
  const [showOnce, setShowOnce] = useState(false);
  const { onLoaded } = p;

  useEffect(() => {
    let live = true;
    setMail(null);
    setError(null);
    api
      .get(p.folder, p.uid)
      .then((m) => {
        if (!live) return;
        setMail(m);
        onLoaded(m);
      })
      .catch((e) => live && setError(String(e?.message ?? e)));
    return () => {
      live = false;
    };
  }, [p.folder, p.uid, onLoaded]);

  const saveFile = async (index: number, name: string) => {
    if (saving !== null) return;
    setSaving(index);
    setSaveNote(null);
    try {
      if (await api.saveAttachment(p.folder, p.uid, index)) setSaveNote({ error: false, text: `Saved ${name}` });
    } catch (e) {
      setSaveNote({ error: true, text: String((e as Error)?.message ?? e) });
    } finally {
      setSaving(null);
    }
  };

  if (error) {
    return (
      <div className="empty">
        <p>{error}</p>
        <button className="btn" onClick={p.onBack}>Back</button>
      </div>
    );
  }
  if (!mail) return <p className="empty">Loading…</p>;

  const images = showOnce || imagePref === "always";
  const remote = mode === "html" && !!mail.html && REMOTE_IMAGE.test(mail.html);

  return (
    <article className="mail-view">
      {p.showSubject && <h2 className="mail-view__subject">{mail.subject || "(no subject)"}</h2>}
      <div className="field">
        <label>From:</label>
        {mail.from && <span className="chip" title={mail.from.email}>{addrLabel(mail.from)}</span>}
        <span className="field__aside">{formatDate(mail.date, true)}</span>
      </div>
      <div className="field">
        <label>To:</label>
        {mail.to.map((t) => <span key={t.email} className="chip" title={addrFull(t)}>{addrLabel(t)}</span>)}
        {mail.cc.length > 0 && <label>Cc:</label>}
        {mail.cc.map((t) => <span key={t.email} className="chip" title={addrFull(t)}>{addrLabel(t)}</span>)}
        {mail.bcc.length > 0 && <label>Bcc:</label>}
        {mail.bcc.map((t) => <span key={t.email} className="chip" title={addrFull(t)}>{addrLabel(t)}</span>)}
      </div>

      {remote && !images && (
        <div className="image-bar" role="status">
          <span>Remote images are blocked. The sender can see when you load them.</span>
          <button className="btn" onClick={() => setShowOnce(true)}>Show images</button>
          <button className="btn btn--ghost" onClick={() => setImagePref("always")}>Always show</button>
        </div>
      )}

      {mail.html && mode === "html" ? (
        <HtmlBody html={mail.html} images={images} />
      ) : (
        <div className="mail-view__body">{mail.text}</div>
      )}

      {mail.attachments.length > 0 && (
        <div className="attachments">
          {mail.attachments.map((a) => (
            <button
              key={a.index}
              type="button"
              className="chip chip--file"
              title={`Save ${a.name}`}
              disabled={saving !== null}
              onClick={() => saveFile(a.index, a.name)}
            >
              ↓ {a.name} · {saving === a.index ? "Saving…" : formatSize(a.size)}
            </button>
          ))}
        </div>
      )}
      {saveNote && (
        <p className={"note" + (saveNote.error ? " note--error" : "")} role="status">{saveNote.text}</p>
      )}

      <div className="actions">
        <button className="btn btn--primary" onClick={() => p.onReply(mail, false)}>Reply</button>
        {p.canReplyAll(mail) && <button className="btn" onClick={() => p.onReply(mail, true)}>Reply all</button>}
        <button className="btn" onClick={() => p.onForward(mail)}>Forward</button>
        {mail.folder === "trash" ? (
          <button className="btn" onClick={() => p.onRestore(mail)}>Move to Inbox</button>
        ) : (
          mail.folder !== "archive" && <button className="btn" onClick={() => p.onArchive(mail)}>Archive</button>
        )}
        <button className="btn" onClick={() => p.onDelete(mail)}>
          {mail.folder === "trash" ? "Delete forever" : "Delete"}
        </button>
        <button className="btn btn--ghost" onClick={() => p.onMarkUnread(mail)}>Mark unread</button>
        {mail.html && (
          <button className="btn btn--ghost" onClick={() => setMode(mode === "html" ? "text" : "html")}>
            {mode === "html" ? "Plain text" : "Formatted"}
          </button>
        )}
        {remote && images && (
          <button className="btn btn--ghost" onClick={() => { setShowOnce(false); setImagePref("ask"); }}>
            Block images
          </button>
        )}
        <button className="btn btn--ghost push-right" onClick={p.onBack}>{p.showSubject ? "Close" : "Back"}</button>
      </div>
    </article>
  );
}
