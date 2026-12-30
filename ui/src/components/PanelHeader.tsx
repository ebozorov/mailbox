import { useEffect, useState, type ReactNode } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import Icon from "./Icon";

/** Tizim sarlavhasi o'chirilgan (tauri.conf.json: decorations), shuning uchun oyna tugmalari shu yerda */
function WindowControls() {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    const win = getCurrentWindow();
    let live = true;
    const sync = () => win.isMaximized().then((m) => live && setMaximized(m)).catch(() => {});
    sync();
    const unlisten = win.onResized(sync);
    return () => {
      live = false;
      unlisten.then((f) => f()).catch(() => {});
    };
  }, []);

  const win = getCurrentWindow();
  const maxLabel = maximized ? "Restore" : "Maximize";
  return (
    <div className="window-controls">
      <button className="icon-btn" onClick={() => win.minimize()} aria-label="Minimize" title="Minimize">
        <Icon name="minimize" />
      </button>
      <button className="icon-btn" onClick={() => win.toggleMaximize()} aria-label={maxLabel} title={maxLabel}>
        <Icon name={maximized ? "restore" : "maximize"} />
      </button>
      <button className="icon-btn" onClick={() => win.close()} aria-label="Close window" title="Close">
        <Icon name="close" />
      </button>
    </div>
  );
}

interface Props {
  title: string;
  /** Sarlavha ustiga borganda chiqadigan izoh */
  titleTip?: string;
  /** Sarlavhadan oldingi tugmalar */
  left?: ReactNode;
  /** O'ng tomondagi tugmalar */
  children?: ReactNode;
}

/** Panel sarlavhasi — oynaning sarlavhasi ham shu: ushlab sudrash va ikki marta bosib kattalashtirish mumkin */
export default function PanelHeader({ title, titleTip, left, children }: Props) {
  return (
    <header className="panel__header" data-tauri-drag-region="deep">
      {left}
      <h1 title={titleTip}>{title}</h1>
      {children}
      {isTauri() && <WindowControls />}
    </header>
  );
}
