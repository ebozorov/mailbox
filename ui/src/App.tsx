import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "./lib/api";
import { formatDate } from "./lib/format";
import AccountSetup from "./components/AccountSetup";
import Compose from "./components/Compose";
import Icon from "./components/Icon";
import MailList from "./components/MailList";
import MailView from "./components/MailView";
import PanelHeader from "./components/PanelHeader";
import { SearchBox, SearchResults } from "./components/Search";
import Sidebar from "./components/Sidebar";
import {
  FOLDERS, addrFull, filesOf, peopleTip, type Account, type Addr, type ComposeInit, type Folder, type FullMessage, type Hit, type Summary, type View,
} from "./lib/types";
import { usePref } from "./lib/usePref";

const POLL_MS = 60_000;

function quote(m: FullMessage): string {
  const who = m.from ? addrFull(m.from) : "someone";
  const when = new Date(m.date).toLocaleString();
  const quoted = m.text.trimEnd().split("\n").map((l) => `> ${l}`).join("\n");
  return `\n\nOn ${when}, ${who} wrote:\n${quoted}\n`;
}

function forwarded(m: FullMessage): string {
  const list = (l: Addr[]) => l.map(addrFull).join(", ");
  const head = [
    `From: ${m.from ? addrFull(m.from) : ""}`,
    `Date: ${new Date(m.date).toLocaleString()}`,
    `Subject: ${m.subject}`,
    `To: ${list(m.to)}`,
    m.cc.length > 0 && `Cc: ${list(m.cc)}`,
  ].filter(Boolean);
  return `\n\n---------- Forwarded message ----------\n${head.join("\n")}\n\n${m.text.trimEnd()}\n`;
}

/** Javob manzillari: takrorlarsiz va (hammaga javobda) o'zimizsiz */
function replyRecipients(m: FullMessage, me: string, all: boolean): { to: string[]; cc: string[] } {
  const sender = m.replyTo.length ? m.replyTo : m.from ? [m.from] : [];
  if (!all) return { to: sender.map(addrFull), cc: [] };
  const seen = new Set([me.toLowerCase()]);
  const pick = (l: Addr[]) =>
    l.filter((a) => {
      const key = a.email.toLowerCase();
      return !seen.has(key) && !!seen.add(key);
    }).map(addrFull);
  return { to: pick([...sender, ...m.to]), cc: pick(m.cc) };
}

const prefixed = (prefix: string, re: RegExp, subject: string) => (re.test(subject) ? subject : `${prefix} ${subject}`);

export default function App() {
  const [account, setAccount] = useState<Account | null | undefined>(undefined);
  const [folder, setFolder] = useState<Folder>("inbox");
  const [view, setView] = useState<View>({ kind: "list" });
  const [lists, setLists] = useState<Partial<Record<Folder, Summary[]>>>({});
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [sidebar, setSidebar] = usePref("sidebar", ["open", "closed"], "open");
  // split — ro'yxat va xat yonma-yon, full — xat butun panelda ochiladi
  const [layout, setLayout] = usePref("layout", ["split", "full"], "split");
  const reqId = useRef(0);
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<Hit[] | null>(null);
  const [syncing, setSyncing] = useState(false);
  // Lokal nusxa har yangilanganda oshadi — ochiq qidiruv qayta bajariladi
  const [synced, setSynced] = useState(0);
  const sync = useRef({ running: false, again: false });

  const sidebarOpen = sidebar === "open";
  const split = layout === "split";
  const listVisible = view.kind === "list" || (split && view.kind === "read");

  useEffect(() => {
    api.getAccount().then(setAccount).catch(() => setAccount(null));
  }, []);

  const syncLocal = useCallback(async () => {
    const s = sync.current;
    s.again = true;
    if (s.running) return;
    s.running = true;
    setSyncing(true);
    while (s.again) {
      s.again = false;
      // Ulanish xatosini ro'yxatning o'zi ko'rsatadi; qidiruv bor nusxada ishlayveradi
      await api.sync().catch(() => {});
      setSynced((n) => n + 1);
    }
    s.running = false;
    setSyncing(false);
  }, []);

  const refresh = useCallback(async (f: Folder) => {
    const id = ++reqId.current;
    setLoading(true);
    try {
      const items = await api.list(f);
      setLists((l) => ({ ...l, [f]: items }));
      if (id === reqId.current) setError(null);
      syncLocal();
    } catch (e) {
      if (id === reqId.current) setError(String((e as Error)?.message ?? e));
    } finally {
      if (id === reqId.current) setLoading(false);
    }
  }, [syncLocal]);

  const term = query.trim();
  useEffect(() => {
    if (!term) {
      setHits(null);
      return;
    }
    let live = true;
    const t = setTimeout(() => {
      api.search(term)
        .then((h) => live && setHits(h))
        .catch((e) => live && setError(String(e?.message ?? e)));
    }, 150);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [term, synced]);

  // Papka almashganda yuklash
  useEffect(() => {
    if (account) refresh(folder);
  }, [account, folder, refresh]);

  // Inbox'ni (va ochiq papkani) vaqti-vaqti bilan yangilash
  useEffect(() => {
    if (!account) return;
    const t = setInterval(() => {
      if (document.hidden) return;
      refresh("inbox");
      if (folder !== "inbox" && listVisible) refresh(folder);
    }, POLL_MS);
    return () => clearInterval(t);
  }, [account, folder, listVisible, refresh]);

  // Inbox o'qilmaganlar soni sidebar'da kerak — boshqa papkada bo'lsak ham yuklab qo'yamiz
  useEffect(() => {
    if (account && folder !== "inbox" && !lists.inbox) refresh("inbox");
  }, [account, folder, lists.inbox, refresh]);

  const patchItem = useCallback((f: Folder, uid: number, change: Partial<Summary> | null) => {
    const patch = <T extends Summary>(items: T[]): T[] =>
      items.flatMap((m) => (m.uid !== uid || m.folder !== f ? [m] : change ? [{ ...m, ...change }] : []));
    setLists((l) => ({ ...l, [f]: l[f] && patch(l[f]) }));
    setHits((h) => h && patch(h));
  }, []);

  const onLoaded = useCallback((m: FullMessage) => patchItem(m.folder, m.uid, { seen: true }), [patchItem]);

  if (account === undefined) {
    return (
      <div className="app app--no-sidebar">
        <main className="panel"><PanelHeader title="Mailbox" /></main>
      </div>
    );
  }
  if (account === null) return <AccountSetup onDone={setAccount} />;

  const openFolder = (f: Folder) => {
    setFolder(f);
    setQuery("");
    setView({ kind: "list" });
  };

  const compose = (init: ComposeInit) => setView({ kind: "compose", init });

  const composeNew = () => compose({ to: [], subject: "", body: "" });

  const openMail = async (m: Summary) => {
    if (m.folder === "drafts") {
      try {
        const d = await api.get("drafts", m.uid);
        // Biz formatlashni (HTML) saqlay olmaymiz: bunday holda asl qoralamani almashtirmaymiz — nusxasini tahrirlaymiz
        compose({
          to: d.to.map(addrFull),
          cc: d.cc.map(addrFull),
          bcc: d.bcc.map(addrFull),
          attachments: filesOf(d),
          subject: d.subject,
          body: d.text,
          inReplyTo: d.inReplyTo,
          draftUid: d.html ? null : d.uid,
          notice: d.html ? "This is a plain text copy. The formatted original stays in Drafts." : undefined,
        });
      } catch (e) {
        setError(String((e as Error)?.message ?? e));
      }
      return;
    }
    setView({ kind: "read", folder: m.folder, uid: m.uid });
  };

  // Ro'yxatdan darhol olib tashlaymiz, xato bo'lsa qayta yuklaymiz
  const act = async (m: FullMessage, op: () => Promise<void>) => {
    patchItem(m.folder, m.uid, null);
    setView({ kind: "list" });
    try {
      await op();
    } catch (e) {
      setError(String((e as Error)?.message ?? e));
    }
    refresh(m.folder);
  };

  const signOut = async () => {
    if (!confirm(`Sign out of ${account.email}? Mail stays on the server.`)) return;
    await api.removeAccount();
    setLists({});
    setView({ kind: "list" });
    setFolder("inbox");
    setQuery("");
    setAccount(null);
  };

  const unread = lists.inbox?.filter((m) => !m.seen).length ?? 0;
  const folderLabel = FOLDERS.find((f) => f.id === folder)?.label ?? folder;
  const selected = view.kind === "read" ? view : null;
  // Qidiruvdan ochilgan xat papkasining ro'yxati hali yuklanmagan bo'lishi mumkin
  const current = selected
    ? [...(lists[selected.folder] ?? []), ...(hits ?? [])].find((m) => m.uid === selected.uid && m.folder === selected.folder)
    : undefined;
  const fullRead = view.kind === "read" && !split;
  const title =
    view.kind === "compose"
      ? view.init.draftUid != null ? "Draft" : "New message"
      : fullRead
        ? current?.subject || "(no subject)"
        : folderLabel;
  const sidebarLabel = sidebarOpen ? "Collapse sidebar" : "Expand sidebar";
  const layoutLabel = split ? "Open messages in full view" : "Show list and message side by side";

  return (
    <div className={"app" + (sidebarOpen ? "" : " app--rail")}>
      <Sidebar
        collapsed={!sidebarOpen}
        active={view.kind === "compose" ? null : folder}
        unread={unread}
        email={account.email}
        demo={api.demo}
        onSelect={openFolder}
        onSignOut={signOut}
      />

      <main className="panel">
        <PanelHeader
          title={title}
          titleTip={fullRead && current ? peopleTip(current) : undefined}
          left={
            <button
              className="icon-btn"
              onClick={() => setSidebar(sidebarOpen ? "closed" : "open")}
              aria-expanded={sidebarOpen}
              aria-label={sidebarLabel}
              title={sidebarLabel}
            >
              <Icon name="sidebar" />
            </button>
          }
        >
          {fullRead && current && (
            <time className="panel__date" dateTime={current.date}>{formatDate(current.date, true)}</time>
          )}
          {listVisible && (
            <button
              className={"icon-btn refresh" + (loading ? " is-spinning" : "")}
              onClick={() => refresh(folder)}
              aria-label="Refresh"
              title="Refresh"
            >
              ↻
            </button>
          )}
          {view.kind !== "compose" && (
            <button
              className="icon-btn"
              onClick={() => setLayout(split ? "full" : "split")}
              aria-label={layoutLabel}
              title={layoutLabel}
            >
              <Icon name={split ? "full" : "split"} />
            </button>
          )}
        </PanelHeader>

        {view.kind === "compose" ? (
          <div className="panel__body">
            <Compose
              init={view.init}
              onSent={() => {
                refresh("drafts");
                refresh("sent");
                openFolder("sent");
              }}
              onDraftSaved={() => refresh("drafts")}
              onClose={() => setView({ kind: "list" })}
            />
          </div>
        ) : (
          <div className={"panes" + (split ? " is-split" : "") + (view.kind === "read" ? " is-reading" : "")}>
            {listVisible && (
              <section className="pane pane--list" aria-label={folderLabel}>
                <SearchBox value={query} onChange={setQuery} />
                {folder === "sent" && !term && (
                  <button className="btn btn--primary compose-btn" onClick={composeNew}>+ New</button>
                )}
                {error && (term || lists[folder]?.length) ? <p className="note note--error">{error}</p> : null}
                {term ? (
                  <SearchResults hits={hits} folder={folder} selected={selected} syncing={syncing} onOpen={openMail} />
                ) : (
                  <MailList
                    mails={lists[folder]}
                    selected={selected}
                    loading={loading}
                    error={error}
                    onOpen={openMail}
                    onRetry={() => refresh(folder)}
                  />
                )}
              </section>
            )}
            {(split || view.kind === "read") && (
              <section className="pane pane--read" aria-label="Message">
                {view.kind === "read" ? (
                  <MailView
                    key={`${view.folder}:${view.uid}`}
                    folder={view.folder}
                    uid={view.uid}
                    showSubject={split}
                    onLoaded={onLoaded}
                    onBack={() => setView({ kind: "list" })}
                    canReplyAll={(m) => {
                      const { to, cc } = replyRecipients(m, account.email, true);
                      return to.length + cc.length > 1;
                    }}
                    onReply={(m, all) =>
                      compose({
                        ...replyRecipients(m, account.email, all),
                        subject: prefixed("Re:", /^re:/i, m.subject),
                        body: quote(m),
                        inReplyTo: m.messageId,
                      })
                    }
                    onForward={(m) =>
                      compose({
                        to: [],
                        subject: prefixed("Fwd:", /^fwd?:/i, m.subject),
                        body: forwarded(m),
                        attachments: filesOf(m),
                      })
                    }
                    onArchive={(m) => act(m, () => api.move(m.folder, m.uid, "archive"))}
                    onRestore={(m) => act(m, () => api.move(m.folder, m.uid, "inbox"))}
                    onDelete={(m) => {
                      if (m.folder === "trash" && !confirm("Delete this message forever?")) return;
                      act(m, () => api.remove(m.folder, m.uid));
                    }}
                    onMarkUnread={(m) => {
                      patchItem(m.folder, m.uid, { seen: false });
                      setView({ kind: "list" });
                      api.setSeen(m.folder, m.uid, false).catch((e) => setError(String(e?.message ?? e)));
                    }}
                  />
                ) : (
                  <p className="empty">Select a message to read</p>
                )}
              </section>
            )}
          </div>
        )}
      </main>
    </div>
  );
}
