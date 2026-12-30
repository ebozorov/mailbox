# Mail

A small, simple, open source mail client for Linux. IMAP and SMTP, one account, no tracking.

![Inbox](docs/images/inbox.png)

This is a hobby project, made for our own use and shared with everyone.

## Features

- Finds server settings from your email address, or lets you enter them by hand
- Inbox, Drafts, Sent, Archive and Trash
- Read, reply, archive, delete, restore, save drafts
- Passwords are kept in the system keyring, never in a file
- Scripts and remote images in HTML mail are blocked

Not there yet: sending or downloading attachments, adding Cc/Bcc, forwarding, search,
messages older than the latest 50 in a folder, multiple accounts, and Outlook/Hotmail
sign-in (it needs OAuth).

## Install and run

**1. Check your architecture**

```sh
uname -m    # x86_64 → amd64, aarch64 → arm64
```

**2. Download**

Open [Releases](https://github.com/ebozorov/mailbox/releases), pick the newest version and
download the file for your architecture:

- Debian, Ubuntu, Mint: `mail_<version>_linux-<arch>.deb`
- Other distributions: `mail_<version>_linux-<arch>.AppImage`

**3. Install and run**

With the `.deb`:

```sh
cd ~/Downloads
sudo apt install ./mail_*_linux-*.deb
mail-client    # or open "Mail" from the applications menu
```

With the `.AppImage` (nothing to install):

```sh
cd ~/Downloads
chmod +x mail_*_linux-*.AppImage
./mail_*_linux-*.AppImage
```

If the AppImage complains about FUSE, add `--appimage-extract-and-run` to the last command.

**4. Add your account**

Enter your email and password and press **Connect**. Gmail, Yahoo and iCloud need an app
password instead of your normal one. The password is saved in the system keyring, so GNOME
Keyring or KWallet must be running.

To remove the `.deb` version: `sudo apt remove mail`

## Build from source

You need Rust, Node.js 22 and, on Debian/Ubuntu, the libraries installed by `make deps`.

```sh
make deps      # system libraries (uses sudo)
make desktop   # run the app
make web       # run the UI in a browser with demo data
make build     # build packages
make test      # unit tests and type check
```

The mail logic lives in `crates/mail-core`, the Tauri shell in `src-tauri`, the UI in `src`.

## Forks and suggestions

Fork it and change it however you like. Suggestions and bug reports are welcome in
[Issues](https://github.com/ebozorov/mailbox/issues). Pull requests are not accepted.

## License

[MIT](LICENSE). The bundled [Caveat](https://github.com/googlefonts/caveat) font is licensed
under the SIL Open Font License 1.1.
