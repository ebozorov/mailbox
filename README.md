# Mailbox

A small, simple, open source mail client for Linux. IMAP and SMTP, one account, no tracking.

![Inbox](docs/images/inbox.png)

This is a hobby project, made for our own use and shared with everyone.

## Features

- Finds server settings from your email address, or lets you enter them by hand
- Inbox, Drafts, Sent, Archive and Trash
- Read, reply, reply all, forward, archive, delete, restore, save drafts
- Search all folders by sender, recipient, subject and text, from a local copy
- Send and save attachments (up to 25 MB per message), Cc and Bcc
- Passwords are kept in the system keyring, never in a file
- Scripts in HTML mail are blocked; remote images load only when you allow them

Not there yet: messages older than the latest 50 in a folder, new mail notifications,
multiple accounts, and Outlook/Hotmail sign-in (it needs OAuth).

## Install and run

**1. Install**

```sh
curl -fsSL https://github.com/ebozorov/mailbox/raw/main/scripts/install.sh | sh
```

[The script](scripts/install.sh) detects your architecture (amd64 or arm64), finds the newest release,
shows you which one it is and asks before installing. It needs no `sudo` and puts everything in
your home folder:

| What | Where |
| --- | --- |
| Program | `~/.local/bin/mailbox` |
| Menu entry | `~/.local/share/applications/mailbox.desktop` |
| Icon | `~/.local/share/icons/hicolor/scalable/apps/mailbox.svg` |

If `~/.local/bin` is not in your `PATH`, it offers to add it to your shell's config file
(such as `.bashrc` or `.bash_profile`). Nothing is changed unless you answer yes.

To install a specific [release](https://github.com/ebozorov/mailbox/releases):

```sh
curl -fsSL https://github.com/ebozorov/mailbox/raw/main/scripts/install.sh | sh -s -- v0.1.0-beta.2
```

Add `-y` to install without questions; `PATH` is then left alone.

**2. Run**

Open **Mailbox** from the applications menu, or run:

```sh
mailbox
```

**3. Add your account**

Enter your email and password and press **Connect**. Gmail, Yahoo and iCloud need an app
password instead of your normal one. The password is saved in the system keyring, so GNOME
Keyring or KWallet must be running.

Settings are stored in `~/.config/mailbox/`. So is a local copy of the messages the app has
loaded, used for search:

- `mail.json`: sender, recipients, subject and date. Not encrypted, readable only by your user.
- `mail/`: the text of each message in its own file, encrypted with AES-256-GCM. The key is in the
  system keyring. Attachments are not saved.

Signing out deletes the copy and its key.

**Update:** run the install command again. It stops if you already have the newest version.

**Remove:**

```sh
rm ~/.local/bin/mailbox ~/.local/share/applications/mailbox.desktop \
   ~/.local/share/icons/hicolor/scalable/apps/mailbox.svg
```

## Build from source

You need Rust, Node.js 22 and, on Debian/Ubuntu, the libraries installed by `make deps`.

```sh
make deps      # system libraries (uses sudo)
make desktop   # run the app
make web       # run the UI in a browser with demo data
make build     # build packages
make test      # unit tests and type check
```

| Folder | What is in it |
| --- | --- |
| `ui` | The interface (React, TypeScript) |
| `desktop` | The Tauri desktop shell |
| `core` | The mail logic (IMAP, SMTP), independent of Tauri |
| `scripts` | The install script |

## Forks and suggestions

Fork it and change it however you like. Suggestions and bug reports are welcome in
[Issues](https://github.com/ebozorov/mailbox/issues). Pull requests are not accepted.

## License

[MIT](LICENSE). The bundled [Caveat](https://github.com/googlefonts/caveat) font is licensed
under the SIL Open Font License 1.1.
