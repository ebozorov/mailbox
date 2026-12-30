import { formatDate } from "../lib/format";
import { addrLabel, type Summary } from "../lib/types";

interface Props {
  mails: Summary[] | undefined;
  /** Yonma-yon ko'rinishda ochiq turgan xat */
  selected: number | null;
  loading: boolean;
  error: string | null;
  onOpen: (m: Summary) => void;
  onRetry: () => void;
}

export default function MailList({ mails, selected, loading, error, onOpen, onRetry }: Props) {
  if (error && !mails?.length) {
    return (
      <div className="empty">
        <p>{error}</p>
        <button className="btn" onClick={onRetry}>Try again</button>
      </div>
    );
  }
  if (!mails) return <p className="empty">{loading ? "Loading…" : ""}</p>;
  if (mails.length === 0) return <p className="empty">Nothing here yet</p>;

  return (
    <ul className="mail-list">
      {mails.map((m) => {
        const outgoing = m.folder === "sent" || m.folder === "drafts";
        const who = outgoing ? `To: ${m.to.map(addrLabel).join(", ") || "—"}` : addrLabel(m.from) || "(unknown)";
        return (
          <li key={m.uid}>
            <button
              className={"mail-row" + (m.seen ? "" : " is-unread") + (m.uid === selected ? " is-selected" : "")}
              aria-current={m.uid === selected || undefined}
              onClick={() => onOpen(m)}
            >
              <span className="mail-row__who">{who}</span>
              <span className="mail-row__subject">{m.subject || "(no subject)"}</span>
              <span className="mail-row__date">{formatDate(m.date)}</span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
