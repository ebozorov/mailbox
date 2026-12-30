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
sign-in (it needs OAuth). Gmail, Yahoo and iCloud need an app password.

## Install

Packages for Linux **amd64** and **arm64** (`.deb` and `.AppImage`) are published on the
[Releases](https://github.com/ebozorov/mailbox/releases) page. A running keyring service
such as GNOME Keyring or KWallet is required.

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
