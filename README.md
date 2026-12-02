> **This is a fork of [MidnightTale/Line-GTK](https://github.com/MidnightTale/Line-GTK)** with Traditional Chinese (Taiwan) support and stability fixes. All credit for the original client goes to its author.
>
> **本專案 fork 自 [MidnightTale/Line-GTK](https://github.com/MidnightTale/Line-GTK)**，加上繁體中文介面與穩定性改進。原始程式的功勞屬於原作者。

## 這個 fork 改了什麼

LINE 官方 Chrome 擴充功能將於 2027-01-26 停止服務，Linux 上就沒有官方的使用方式了。這個 fork 的目標是讓 Line-GTK 成為能日常使用的 Linux LINE 用戶端。

- **繁體中文（台灣）介面**
- **Letter Sealing（端對端加密）相容性修正**
  - Line-GTK 傳出的群組訊息，手機和其他電腦現在都能正常解密（根本原因回報為 [evex-dev/linejs#301](https://github.com/evex-dev/linejs/issues/301)，上游已在 linejs 3.6.13 修正，本專案已升級）。
  - 對方換過加密金鑰後的舊訊息也能解開。
  - 登入前的加密訊息無法解密時，會顯示說明，不再顯示 `(none)`。
- **聊天清單**：仿官方 App 的版面，顯示最後一則訊息、時間、未讀數、群組名稱與發言者；右鍵可置頂或隱藏聊天室，並可依好友／群組／官方帳號篩選（可複選）。
- **訊息**：已讀狀態、LINE 表情貼（sticon）、網址預覽、位置資訊卡片，送出速度也更快；往上捲動會自動載入更早的訊息。
- **右鍵選單**：表情回應、引用回覆、複製、收回（24 小時內）、圖片影片另存新檔／在資料夾中顯示／複製圖片。別人收回的訊息會顯示「XXX已收回訊息」，與官方 App 相同。
- **群組 @提及**：輸入 @ 選擇成員或「所有人」；被提及時，即使群組已關閉通知也會提醒。
- **搜尋與草稿**：Ctrl+F 搜尋目前聊天室已載入的訊息；切換聊天室時，未送出的文字會保留。
- **通知直接回覆**：桌面通知上的「回覆」按鈕會開啟小視窗，不用切換聊天室。
- **連線**：睡眠喚醒或斷線恢復後自動重新同步，並改用新的網路連線，不會卡在逾時；剛送出的訊息不會被蓋掉。
- **桌面整合**：工作列未讀數字、只允許開一個視窗。
- **輸入框**：預設一行，按 Shift+Enter 才往下擴展；打開聊天室會自動 focus 到輸入框。
- **設定**：快取頁面顯示各類快取大小，並可清除網址預覽快取。
- **其他**：修正 QR 登入；減少啟動時的請求量，降低被 LINE 判定異常的風險；關閉程式時一併結束背景 sidecar；登入資料原子寫入並保存更新後的權杖，開機時網路還沒好會自動重試；下載與圖片解碼設有大小上限。

部分功能參考並移植自其他 fork（[WindyWin](https://github.com/WindyWin/Line-GTK)、[TangerineNightmare/line-gtk-super](https://github.com/TangerineNightmare/line-gtk-super)、[yu88569](https://github.com/yu88569/Line-yux)、[Coded5](https://github.com/Coded5/Line-GTK)、[urguide](https://github.com/urguide/line-rust)），來源記載於各 commit 訊息中。

## What this fork changes

The official LINE Chrome extension shuts down on 2027-01-26, leaving Linux without an official client. This fork aims to make Line-GTK usable as a daily driver.

- **Traditional Chinese (Taiwan) UI**
- **Letter Sealing (E2EE) interop fixes**
  - Group messages sent from Line-GTK now decrypt on phones and other desktops (root cause reported as [evex-dev/linejs#301](https://github.com/evex-dev/linejs/issues/301), fixed upstream in linejs 3.6.13, which this fork uses).
  - Messages sealed with a contact's rotated key decrypt again.
  - Messages sealed before this login show an explanation instead of `(none)`.
- **Chat list** in the style of the official app: last message, time, unread count, group names and senders; right-click to pin or hide a chat, and filter by friends / groups / official accounts (any combination).
- **Messages**: read receipts, LINE emoji (sticons), link previews, location cards, and faster sending; scrolling up loads older messages.
- **Message menu** (right-click): reactions, quoted replies, copy, unsend (within 24 hours), and Save as / Show in folder / Copy image for media. Messages unsent by others show "… unsent a message", as in the LINE apps.
- **Group @mentions**: type @ to pick a member or "All"; a mention still notifies in a muted group.
- **Search and drafts**: Ctrl+F searches the loaded messages of the open chat; unsent text is kept per chat.
- **Reply from notifications**: a Reply button on desktop notifications opens a small reply window.
- **Connection**: re-syncs after suspend or a network drop on fresh connections (no more request timeouts after resume), and just-sent messages are no longer lost from the open thread.
- **Desktop**: unread badge on the taskbar, single instance.
- **Composer** starts at one line and grows on Shift+Enter; opening a chat focuses it.
- **Settings** show the size of each cache, with a new link-preview cache.
- **Other**: QR login fix, fewer startup requests (less likely to look unusual to LINE), the sidecar exits with the app, the session file is written atomically and refreshed tokens are saved, boot restore retries while the network comes up, and downloads and image decoding are bounded.

Some features are ported from or based on other forks ([WindyWin](https://github.com/WindyWin/Line-GTK), [TangerineNightmare/line-gtk-super](https://github.com/TangerineNightmare/line-gtk-super), [yu88569](https://github.com/yu88569/Line-yux), [Coded5](https://github.com/Coded5/Line-GTK), [urguide](https://github.com/urguide/line-rust)); each commit message names its source.

編譯與安裝方式請見下方 [Build and run](#build-and-run) / See [Build and run](#build-and-run) below.

> Unofficial client, not affiliated with LY Corporation. Use at your own risk.
> 非官方用戶端，與 LY Corporation 無關，使用風險請自行評估。

---

Unofficial native LINE client for Linux. GTK4 / Libadwaita UI with a Deno protocol sidecar ([linejs](https://github.com/evex-dev/linejs)).


![main](./assets/761546283_1013837091419784_4898538377611644175_n.jpg)

---

## Implementation

- [x] QR login (additional device)
- [x] Chats, messages, stickers, friends
- [x] Photos, video, voice messages, files
- [x] Paste and drag-and-drop attachments
- [x] In-app viewers (image, video, PDF, text)
- [x] Downloads, tray, Thai / English / Traditional Chinese, themes
- [x] Discord RPC
- [ ] Voice call (WIP)
- [ ] Account switcher

---

## Requirements

| Dependency | Notes |
| --- | --- |
| Rust | stable toolchain |
| GTK4 + Libadwaita | `pacman -S gtk4 libadwaita` |
| Deno | Build-time protocol compiler; source-tree runs use `deno` or `DENO` |
| ffmpeg / ffprobe | voice record, video thumbs |
| Optional | `pdftoppm`, `pdftotext` for PDF preview |

Wayland and X11 both work. Tested mainly on Arch-based desktops.

---

## Install (Arch / AUR)

> The AUR packages and the Flatpak bundle below are upstream builds and do not include this fork's changes. To use this fork, see [Build and run](#build-and-run).
> 下面的 AUR 套件和 Flatpak 是原專案的版本，不含這個 fork 的修改；要使用這個 fork，請參考 [Build and run](#build-and-run) 自行編譯。

```bash
# Development snapshot
yay -S line-gtk-git

# Tagged release
yay -S line-gtk
```

## Install (Flatpak bundle)
```bash
flatpak install --user ./line-gtk-0.1.2-x86_64.flatpak
flatpak run dev.linegtk.LineGtk
```

## Build and run

```bash
git clone https://github.com/ToRoPaPa/Line-GTK-TW.git
cd Line-GTK-TW
cargo build --release
./target/release/line-gtk
```

## Development checks

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
deno task --config protocol/deno.json check
```

---

## Warning

This is an unofficial client. Using it may violate LINE Terms of Service. Prefer a secondary account or device session. Expect breakage when LINE changes login or crypto.

---

## Acknowledgments

The original Line-GTK client is by [MidnightTale](https://github.com/MidnightTale/Line-GTK); this repository is a fork of it.

Protocol and E2EE talk to LINE through [linejs](https://github.com/evex-dev/linejs) by [evex-dev](https://github.com/evex-dev). This app is a GTK frontend around that library; it is not affiliated with LINE Corporation or evex-dev.

---

## License

[GPL-3.0-or-later](LICENSE)
