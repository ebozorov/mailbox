import Icon from "./Icon";
import { Rows } from "./MailList";
import { FOLDERS, type Folder, type Hit, type Summary } from "../lib/types";

export function SearchBox({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  return (
    <div className="search" role="search">
      <Icon name="search" />
      <input
        className="search__input"
        aria-label="Search all folders"
        placeholder="Search"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => e.key === "Escape" && onChange("")}
      />
      {value && (
        <button className="chip__x" onClick={() => onChange("")} aria-label="Clear search" title="Clear search">×</button>
      )}
    </div>
  );
}

interface Props {
  /** null — birinchi natija hali kelmagan */
  hits: Hit[] | null;
  /** Ochiq papka natijalari birinchi turadi */
  folder: Folder;
  selected: { folder: Folder; uid: number } | null;
  /** Lokal nusxa hali to'ldirilmoqda — natija to'liq bo'lmasligi mumkin */
  syncing: boolean;
  onOpen: (m: Summary) => void;
}

export function SearchResults({ hits, folder, selected, syncing, onOpen }: Props) {
  if (!hits) return <p className="empty">Searching…</p>;
  const groups = [...FOLDERS].sort((a, b) => Number(b.id === folder) - Number(a.id === folder));
  return (
    <>
      {syncing && <p className="note" role="status">Still loading messages…</p>}
      {hits.length === 0 && !syncing && <p className="empty">Nothing found</p>}
      {groups.map(({ id, label }) => {
        const mails = hits.filter((m) => m.folder === id);
        return mails.length > 0 && (
          <section key={id} aria-label={label}>
            <h2 className="search__group">{label}</h2>
            <Rows mails={mails} selected={selected} onOpen={onOpen} />
          </section>
        );
      })}
    </>
  );
}
