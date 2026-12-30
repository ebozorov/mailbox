# Design

How Mailbox looks and behaves. The source of truth is
[`ui/src/styles.css`](../ui/src/styles.css); update this file when the rules below change.

![Inbox](images/inbox.png)

## Principles

- **Small and calm.** One window, one account, a few actions. No toolbars full of icons.
- **Handwritten feel.** Large Caveat text on flat, muted colors, like a paper notebook.
- **Words over icons.** Mail actions are text buttons. Icons are only for folders, the window and the layout.
- **Private by default.** Nothing remote loads until the user allows it.

## Color

Always use the CSS variables, never raw values. Dark mode follows the system
(`prefers-color-scheme`); there is no switch in the app.

| Variable | Light | Dark | Used for |
| --- | --- | --- | --- |
| `--sidebar` | `#c4ceda` | `#22282e` | Sidebar background |
| `--sidebar-active` | `#a9be8a` | `#3a4d2c` | Active folder; hover at 45% |
| `--accent-bar` | `#5f8d1c` | same | Left bar of the active folder |
| `--panel` | `#d3d8de` | `#1b1f23` | Main background |
| `--header` | `#2f5b45` | `#24473a` | Header bar |
| `--header-text` | `#eef3e6` | same | Text and icons in the header |
| `--chip` | `#b9c8b0` | `#34452f` | Chips, tags, selected message |
| `--line` | `#b5bcc4` | `#333a41` | Dividers, button borders |
| `--text` | `#22272b` | `#e3e7ea` | Main text |
| `--muted` | `#5d6670` | `#9aa3ab` | Labels, dates, read senders |
| `--primary` | `#6b9a1e` | same | Main button, badge, links, focus ring |
| `--primary-hover` | `#5c8717` | same | Main button hover |
| `--primary-text` | `#eef6e0` | same | Text on `--primary` |
| `--danger` | `#a3341f` | `#f08a73` | Errors, invalid addresses |
| `--warn` | `#8a5a00` | `#e2b04a` | Warnings |

Make hover and tint shades with `color-mix()` from these variables instead of adding new colors.
There are no shadows or gradients.

## Typography

- **Caveat** (`--font`) is the interface font. It is small for its size, so sizes are larger than usual.
- **`system-ui`** is for the brand name, the account email, the refresh symbol and HTML mail.

| Size | Used for |
| --- | --- |
| 32px | Folders, header title |
| 30px | Message subject, large button |
| 26–28px | Message text, fields, chips, empty states |
| 24px | Buttons |
| 22px | Base size, message list, notes |
| 18–20px | Dates, file chips, badge, small notes |

Weight 700 marks unread messages; 600 is for titles and subjects.

## Shape and spacing

- Dividers and button borders are 2px.
- Corners: 8px for buttons, 6px for icon buttons and message frames, fully round for chips and badges.
- Panel padding is `10px 20px 20px`; rows and fields use `12px 8px`.

## Layout

The window opens at 1000×640 and cannot be smaller than 640×420.

```
┌──────────┬───────────────────────────────┐
│ Brand    │ Header (title, view, window)  │
│ Folders  ├───────────┬───────────────────┤
│          │ List      │ Message           │
│          │           │                   │
│ Account  │           │                   │
└──────────┴───────────┴───────────────────┘
```

- **Sidebar:** 230px, or 180px when the window is 720px or narrower. It collapses to a 64px
  icon rail, never fully away; folder names then show as tooltips.
- **Header:** the system title bar is off, so this bar also moves the window and holds
  minimize, maximize and close.
- **Split view** (default): list and message side by side. The list takes 36%, between 270 and 460px.
- **Full view:** the message replaces the list, and its subject becomes the header title.
- **Message head:** subject on the left, date on the right. Sender and recipients are in the subject's tooltip.
- **New message** starts from the "+ New" button at the top of Sent.
- **Search** sits at the top of every folder's list and covers all folders. Results are grouped by folder,
  the open one first; a line of text is shown when the match is in the message body.
- **Compose** always takes the whole panel.

Panes adapt to their own width with container queries, not to the window:

| Width | Change |
| --- | --- |
| Panes ≤ 620px | Split view shows only the list or only the message |
| Pane ≤ 760px | Smaller buttons in the message |
| Pane ≤ 520px | List rows use two lines, with the subject below |

Sidebar, layout and remote image choices are remembered with `usePref`.

## Components

| Component | Class | Rules |
| --- | --- | --- |
| Main button | `.btn--primary` | One per view: Send, Reply, Connect. `+ New` is in the Sent list |
| Button | `.btn` | Other actions |
| Quiet button | `.btn--ghost` | Rare or leaving actions: Mark unread, Close, Discard |
| Icon button | `.icon-btn` | Header only; the collapsed sidebar uses `.nav-item` with `data-tip`. Needs `aria-label` and `title` |
| Text link | `.link` | Small secondary actions: Sign out, Cc/Bcc |
| Chip | `.chip` | Recipients in compose, and files. `.chip--bad` marks an invalid address |
| Field | `.field` | Label and value on one line with a divider below |
| Note | `.note` | Message inside a view; `--warn` and `--error` variants |
| Empty state | `.empty` | Centered text for empty, loading and failed views |

Icons live in [`Icon.tsx`](../ui/src/components/Icon.tsx): a 16×16 grid drawn at 18px,
with a 1.3 stroke, round ends, no fill and `currentColor`.

## Behavior

- **Moving or deleting** updates the list at once, then reloads it from the server.
- **Confirmation** is asked only for deleting forever and signing out.
- **Progress** is shown in the button itself: "Sending…", "Saving…", "Saved ✓".
- **Errors** appear where the problem is. If the list is empty, there is a "Try again" button.
- **Failed connection** during setup opens the server settings.
- **HTML mail** is shown on white in a sandboxed frame, in dark mode too. Scripts are always
  blocked; remote images need "Show images" or "Always show".

## Text

- English, short and plain. Sentence case: "Save draft", not "Save Draft".
- Buttons say what happens: "Move to Inbox", "Delete forever".
- Use `…` for work in progress. Missing values are written as "(no subject)" or "(unknown)".

## Accessibility

- Everything clickable is a real `<button>`, `<a>` or form control.
- Keep the 2px `--primary` focus ring on buttons and inputs.
- Unread is shown by weight as well as color.
- Errors in forms use `role="alert"`; status messages use `role="status"`.
