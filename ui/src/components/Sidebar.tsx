import Icon from "./Icon";
import { FOLDERS, type Folder } from "../lib/types";

interface Props {
  /** Yig'ilgan holat: faqat ikonkalar, nomi tooltip'da */
  collapsed: boolean;
  active: Folder | null;
  unread: number;
  email: string;
  demo: boolean;
  onSelect: (f: Folder) => void;
  onSignOut: () => void;
}

export default function Sidebar({ collapsed, active, unread, email, demo, onSelect, onSignOut }: Props) {
  return (
    <aside className={"sidebar" + (collapsed ? " sidebar--rail" : "")}>
      <div className="brand" data-tauri-drag-region="deep">
        <img src="/icon.svg" alt="" />
        {!collapsed && <span>Mailbox</span>}
        {!collapsed && demo && <span className="tag">demo</span>}
      </div>

      <nav>
        {FOLDERS.map((f) => (
          <button
            key={f.id}
            className={"nav-item" + (active === f.id ? " is-active" : "")}
            onClick={() => onSelect(f.id)}
            aria-label={collapsed ? (f.id === "inbox" && unread > 0 ? `${f.label}, ${unread} unread` : f.label) : undefined}
            data-tip={collapsed ? f.label : undefined}
          >
            <Icon name={f.id} />
            {!collapsed && <span className="nav-item__label">{f.label}</span>}
            {f.id === "inbox" && unread > 0 && <span className="badge">{unread}</span>}
          </button>
        ))}
      </nav>

      <div className="sidebar__footer">
        {collapsed ? (
          <button className="nav-item" onClick={onSignOut} aria-label={`Sign out of ${email}`} data-tip={`Sign out · ${email}`}>
            <Icon name="signOut" />
          </button>
        ) : (
          <div className="account" title={email}>
            <span className="account__email">{email}</span>
            <button className="link" onClick={onSignOut}>Sign out</button>
          </div>
        )}
      </div>
    </aside>
  );
}
