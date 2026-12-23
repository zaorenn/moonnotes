<h1 align="center">MoonNotes</h1>

<p align="center">Fast, quiet notes that live on your computer: real folders, Markdown that formats itself, and a whiteboard inside your notes.<br>
Written in Rust, drawn on the graphics card. Part of FoolMoon. <a href="#türkçe">Türkçe</a></p>

<p align="center"><img src="docs/images/readme-home.webp" width="100%" alt="The page of a folder, its folders shown as stacks of note cards"></p>

## What it does

- **Your notes are files** in folders you choose. No account is needed, and MoonNotes sends no usage counts and no crash reports.
- **Write.** Type `#`, `-`, `[]` or `>` and Markdown formats itself: lists, to-dos, tables, code, maths, pictures, links between notes.
- **Sketch.** A whiteboard inside a note, or as an `.excalidraw` file that excalidraw.com opens.
- **Draw.** Layers with blend modes, masks and live effects, brushes that follow the pen's pressure and tilt, pictures to draw after, and PDF pages
  to draw on. Strokes are smoothed; hold still at the end of one and it becomes a clean line, circle or box. Hold M to select, let go, and
  Ctrl+T moves, turns, sets in perspective or warps it. Liquify brushes, symmetry, and grid, isometric or perspective lines that strokes can follow. Kept as `.ora`, which Krita and GIMP open.
- **Pose.** Put a mannequin or a 3D model of your own (PMX, PMD, VRM, glTF, FBX, OBJ, or the zip it came in) on the canvas and pull it into a pose
  right there, then draw over it. MoonNotes brings no characters; what you may do with a model is up to its maker, whose note is shown on import.
- **Bring your notes** from Obsidian, Logseq, SiYuan, iA Writer, Typora or any folder of Markdown; the originals are left alone.
- **Go back.** Every note keeps its earlier versions.
- **Sync, if you want it**, through a server of your own: see [cloud/selfhost](cloud/selfhost/README.md).
- **A command line**, `moonnotes`, reads and edits the same notes: see [skills/moonnotes](skills/moonnotes/SKILL.md).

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

Bilgisayarında duran hızlı ve sade notlar: gerçek klasörler, yazarken kendini biçimleyen Markdown, notun içinde beyaz tahta,
katmanlı çizim.

- **Notların dosyadır**, seçtiğin klasörlerde durur. Hesap gerekmez; kullanım sayısı ya da hata raporu gönderilmez.
- **Çiz:** katmanlar, katman efektleri, kalem basıncı, üzerinden çizmek için resim ve PDF sayfaları. Çizgi yumuşatılır; sonunda basılı
  bekleyince düzgün çizgi, daire ya da kutu olur. M'ye basılı tutup seç, Ctrl+T ile oynat, döndür, perspektif ver ya da bük. Sıvılaştırma fırçaları,
  simetri ve çizginin izleyebildiği kare, izometrik, perspektif kılavuzları. Dosya `.ora`; Krita ve GIMP de açar.
- **Poz ver:** hazır mankeni ya da kendi 3D modelini (PMX, PMD, VRM, glTF, FBX, OBJ veya zip'i) tuvale koy, elinden tutup çek, üstüne çiz.
  MoonNotes karakter getirmez; modelle ne yapabileceğini yapımcısı belirler, notu içe alırken gösterilir.
- **Yaz, taşı:** tablolar, kod, matematik, resimler; Obsidian, Logseq ve başka uygulamalardan içe alma.
- **Geri dön:** her not eski hallerini saklar.
- **Eşitleme** istersen kendi sunucunla.
- FoolMoon'da seçtiğin görünümü giyer; MoonBrowser ve MoonTerm'den gönderdiklerini alır.

**Kurulum:** FoolMoon → Uygulamalar. **Lisans:** MIT; s1dashu'nun [Quiet](https://github.com/s1dashu/quiet-md) projesi üzerine kuruludur.
