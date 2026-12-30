#!/bin/sh
# Mailbox o'rnatuvchisi (Linux amd64 / arm64). Hammasi uy papkasiga o'rnatiladi, sudo kerak emas.
#
#   curl -fsSL https://github.com/ebozorov/mailbox/raw/main/scripts/install.sh | sh
#   curl -fsSL https://github.com/ebozorov/mailbox/raw/main/scripts/install.sh | sh -s -- v0.1.0
#
# Versiya berilmasa: oxirgi barqaror release, u bo'lmasa oxirgi pre-release.
# O'rnatilgani eng yangisi bo'lsa to'xtaydi; versiya aniq berilsa, uni qayta (yoki eskisini) o'rnatadi.
# -y  so'ramasdan o'rnatadi (shell sozlamalariga, ya'ni PATH'ga tegmaydi)
set -eu

REPO="ebozorov/mailbox"
API="https://api.github.com/repos/$REPO/releases"

die() { echo "Error: $*" >&2; exit 1; }
fetch() { curl -fsSL --retry 2 --connect-timeout 15 "$@"; }
# JSON'dan birinchi mos maydon (jq talab qilinmaydi)
field() { printf '%s\n' "$json" | grep -oE "\"$1\": *(\"[^\"]*\"|true|false)" | head -n 1 | sed -E 's/^"[^"]*": *//; s/"//g'; }
# Uy papkasini ~ bilan qisqartiradi
short() { case "$1" in "$HOME"/*) echo "~${1#"$HOME"}" ;; *) echo "$1" ;; esac; }
# `curl | sh` da stdin band, shuning uchun terminal bilan to'g'ridan-to'g'ri ishlaymiz
has_tty() { (: </dev/tty) 2>/dev/null; }
ask() { printf '%s ' "$1" >/dev/tty; answer=""; read -r answer </dev/tty || true; }

# $1 versiya $2 dan yangimi (pre-release o'z barqaror versiyasidan eski: 0.1.0-beta.1 < 0.1.0)
newer() {
  [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sed 's/-/~/' | sort -V | tail -n 1 | sed 's/~/-/')" = "$1" ]
}

# Foydalanuvchi shell'i o'qiydigan, tizimda bor sozlama faylini tanlaydi
shell_config() {
  case "$(basename "${SHELL:-sh}")" in
    zsh) set -- "${ZDOTDIR:-$HOME}/.zshrc" ;;
    fish) set -- "${XDG_CONFIG_HOME:-$HOME/.config}/fish/config.fish" ;;
    bash) set -- "$HOME/.bashrc" "$HOME/.bash_profile" "$HOME/.bash_login" "$HOME/.profile" ;;
    *) set -- "$HOME/.profile" ;;
  esac
  for f in "$@"; do [ -f "$f" ] && { echo "$f"; return; }; done
  echo "$1" # hech biri yo'q — birinchisi yaratiladi
}

offer_path() {
  case ":$PATH:" in *":$bin:"*) return ;; esac

  rc=$(shell_config)
  case "$rc" in
    *.fish) line='fish_add_path "$HOME/.local/bin"' ;;
    *) line='export PATH="$HOME/.local/bin:$PATH"' ;;
  esac

  echo
  echo "$(short "$bin") is not in your PATH, so the 'mailbox' command will not be found."
  if [ -f "$rc" ] && grep -qxF "$line" "$rc"; then
    echo "$(short "$rc") already adds it. Open a new terminal to use it."
    return
  fi
  if [ "$yes" = 0 ]; then
    echo "This line can be added to the end of $(short "$rc"):"
    echo "  $line"
    ask "Add it? [y/N]"
    case "$answer" in
      y|Y|yes|Yes|YES)
        mkdir -p "$(dirname "$rc")"
        if printf '\n# Mailbox\n%s\n' "$line" >>"$rc"; then
          echo "Added. Open a new terminal to use it."
          return
        fi
        echo "Could not write to $(short "$rc")." ;;
    esac
  fi
  echo "PATH was not changed. To add it yourself, put this line in $(short "$rc"):"
  echo "  $line"
}

# Hammasi funksiya ichida: skript yarim yuklansa, hech narsa bajarilmaydi
main() {
  version="" yes=0
  for arg in "$@"; do
    case "$arg" in
      -y|--yes) yes=1 ;;
      -*) die "unknown option: $arg" ;;
      *) version="v${arg#v}" ;;
    esac
  done

  [ "$(uname -s)" = Linux ] || die "only Linux is supported"
  [ "$(id -u)" != 0 ] || die "run this as your normal user, without sudo"
  for c in curl sha256sum; do command -v "$c" >/dev/null || die "'$c' is required"; done
  case "$(uname -m)" in
    x86_64) arch=amd64 ;;
    aarch64) arch=arm64 ;;
    *) die "unsupported architecture: $(uname -m) (only amd64 and arm64)" ;;
  esac

  if [ -n "$version" ]; then
    json=$(fetch "$API/tags/$version") || die "release $version not found, see https://github.com/$REPO/releases"
  else
    # /latest pre-release'larni hisobga olmaydi
    json=$(fetch "$API/latest" 2>/dev/null) || json=$(fetch "$API?per_page=1") || die "could not reach GitHub"
  fi
  tag=$(field tag_name)
  [ -n "$tag" ] || die "no releases yet, see https://github.com/$REPO/releases"
  printf '%s' "$tag" | grep -qE '^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$' || die "unexpected release tag: $tag"

  type=stable
  [ "$(field prerelease)" = true ] && type="pre-release (for testing)"
  file="mailbox_${tag#v}_linux-$arch.AppImage"
  bin="$HOME/.local/bin"
  target="$bin/mailbox"
  data="${XDG_DATA_HOME:-$HOME/.local/share}"
  desktop="$data/applications/mailbox.desktop"
  icon="$data/icons/hicolor/scalable/apps/mailbox.svg"
  note="" installed="" change=""
  if [ -e "$target" ]; then
    note=" (replaces the existing file)"
    # Versiyani menyu yozuvida saqlaymiz; eski skript o'rnatganida u bo'lmaydi
    [ -f "$desktop" ] && installed=$(sed -n 's/^X-Mailbox-Version=//p' "$desktop" | head -n 1)
  fi
  if [ -n "$installed" ]; then
    if [ -z "$version" ] && ! newer "$tag" "$installed"; then
      if [ "$tag" = "$installed" ]; then
        echo "Mailbox $installed is already up to date."
      else
        echo "Mailbox $installed is installed, newer than the latest release $tag."
      fi
      echo "To install $tag anyway, add its version to the command: sh -s -- $tag"
      offer_path
      return
    fi
    if [ "$tag" = "$installed" ]; then change="reinstall $tag"
    elif newer "$tag" "$installed"; then change="update $installed -> $tag"
    else change="DOWNGRADE $installed -> $tag"; fi
  fi

  echo "Mailbox"
  if [ -n "$change" ]; then echo "  Action:        $change"; fi
  echo "  Release:       $tag, $type"
  echo "  Published:     $(field published_at | cut -c 1-10)"
  echo "  Architecture:  $arch"
  echo "  Release notes: https://github.com/$REPO/releases/tag/$tag"
  echo "  Program:       $(short "$target")$note"
  echo "  Menu entry:    $(short "$desktop")"
  echo "  Icon:          $(short "$icon")"
  echo

  if [ "$yes" = 0 ]; then
    has_tty || die "no terminal to ask for confirmation, pass -y to install"
    ask "Install this release? [Y/n]"
    case "$answer" in ""|y|Y|yes|Yes|YES) ;; *) echo "Cancelled."; exit 0 ;; esac
  fi

  mkdir -p "$bin" "$(dirname "$desktop")" "$(dirname "$icon")"
  # Shu diskning o'zida yuklaymiz: oxirgi `mv` bir zumda almashtiradi, ilova ochiq bo'lsa ham
  tmp=$(mktemp -d "$bin/.mailbox-install.XXXXXX")
  trap 'rm -rf "$tmp"' EXIT
  trap 'exit 1' INT TERM

  url="https://github.com/$REPO/releases/download/$tag"
  echo "Downloading $file..."
  fetch -o "$tmp/$file" "$url/$file" || die "could not download $url/$file"
  fetch -o "$tmp/SHA256SUMS.txt" "$url/SHA256SUMS.txt" || die "could not download checksums"
  (cd "$tmp" && awk -v f="$file" '$2 == f || $2 == "*" f' SHA256SUMS.txt >sum && [ -s sum ] && sha256sum -c sum >/dev/null 2>&1) ||
    die "checksum does not match, nothing was installed"
  echo "Checksum OK."

  chmod 755 "$tmp/$file"
  mv -f "$tmp/$file" "$target"

  # Older releases keep the icon in public/, newer ones in ui/public/
  if fetch -o "$tmp/icon.svg" "https://github.com/$REPO/raw/$tag/ui/public/icon.svg" 2>/dev/null ||
    fetch -o "$tmp/icon.svg" "https://github.com/$REPO/raw/$tag/public/icon.svg"; then
    chmod 644 "$tmp/icon.svg"
    mv -f "$tmp/icon.svg" "$icon"
  else
    echo "Warning: could not download the icon, the menu entry will have a generic one." >&2
  fi

  # Exec to'liq yo'l bilan: menyu PATH'ga bog'liq bo'lmaydi
  cat >"$desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Mailbox
Comment=Simple mail client
Exec="$target"
Icon=$icon
Terminal=false
Categories=Network;Email;
StartupWMClass=mailbox
X-Mailbox-Version=$tag
EOF
  if command -v update-desktop-database >/dev/null; then
    update-desktop-database "$(dirname "$desktop")" >/dev/null 2>&1 || true
  fi

  echo
  echo "Mailbox $tag is installed: $(short "$target")"
  echo "Open \"Mailbox\" from the applications menu, or run: mailbox"
  if ! command -v fusermount3 >/dev/null && ! command -v fusermount >/dev/null; then
    echo
    echo "FUSE is missing and Mailbox needs it to start. On Debian/Ubuntu: sudo apt install fuse3"
  fi
  offer_path
}

main "$@"
