<h1 align="center">MoonNotes</h1>

<p align="center">Fast, quiet notes that live on your computer: real folders, Markdown that formats itself, and a whiteboard inside your notes.<br>
Written in Rust, drawn on the graphics card. Part of FoolMoon. <a href="#türkçe">Türkçe</a></p>

<p align="center"><img src="docs/images/readme-home.webp" width="100%" alt="The page of a folder, its folders shown as stacks of note cards"></p>

## What it does

- **Your notes are files** in folders you choose. No account is needed, and MoonNotes sends no usage counts and no crash reports.
- **Write.** Type `#`, `-`, `[]` or `>` and Markdown formats itself: lists, to-dos, tables, code, maths, pictures, links between notes.
- **Draw.** A whiteboard inside a note, or as an `.excalidraw` file that excalidraw.com opens.
- **Bring your notes** from Obsidian, Logseq, SiYuan, iA Writer, Typora or any folder of Markdown; the originals are left alone.
- **Go back.** Every note keeps its earlier versions.
- **Sync, if you want it**, through a server of your own: see [cloud/selfhost](cloud/selfhost/README.md).
- **A command line**, `moonnotes`, reads and edits the same notes: see [docs/design/CLI.md](docs/design/CLI.md).

<p align="center"><img src="docs/images/readme-write.webp" width="49%" alt="A long note with maths and a table"> <img src="docs/images/readme-board.webp" width="49%" alt="A board with pictures, boxes and arrows"></p>

## With the other FoolMoon apps

MoonNotes wears the look chosen in FoolMoon, and takes what MoonBrowser and MoonTerm send it: a page, a selection, a few lines of code.
It is installed and updated from [FoolMoon](https://github.com/zaorenn/foolmoon-launcher) → Apps, and works the same without FoolMoon.

## Build

```powershell
cargo run --release
```

The repository keeps parts of the original for macOS, Linux and phones; MoonNotes is made and tried on Windows.

## Licence

MIT, see [LICENSE](LICENSE). MoonNotes is made from [Quiet](https://github.com/s1dashu/quiet-md) by s1dashu, MIT; the copyright of that work stays
with its author. [NOTICE](NOTICE) says what was changed and left out, [THIRD_PARTY.md](THIRD_PARTY.md) what it carries from others.

---

## Türkçe

Bilgisayarında duran hızlı ve sade notlar: gerçek klasörler, yazarken kendini biçimleyen Markdown, notun içinde beyaz tahta.

- **Notların dosyadır**, seçtiğin klasörlerde durur. Hesap gerekmez; kullanım sayısı ya da hata raporu gönderilmez.
- **Yaz, çiz, taşı:** tablolar, kod, matematik, resimler; Obsidian, Logseq ve başka uygulamalardan içe alma.
- **Geri dön:** her not eski hallerini saklar.
- **Eşitleme** istersen kendi sunucunla.
- FoolMoon'da seçtiğin görünümü giyer; MoonBrowser ve MoonTerm'den gönderdiklerini alır.

**Kurulum:** FoolMoon → Uygulamalar. **Lisans:** MIT; s1dashu'nun [Quiet](https://github.com/s1dashu/quiet-md) projesi üzerine kuruludur.
