<h1 align="center">MoonNotes</h1>

<p align="center">Fast, quiet notes that live on your computer: real folders, Markdown that formats itself, and a whiteboard inside your notes.<br>
Written in Rust, drawn on the graphics card. Part of FoolMoon. <a href="#türkçe">Türkçe</a></p>

<p align="center"><img src="docs/images/readme-home.webp" width="100%" alt="The page of a folder, its folders shown as stacks of note cards"></p>

## What it does

- **Your notes are files** in folders you choose. No account is needed, and MoonNotes sends no usage counts and no crash reports.
- **Write.** Type `#`, `-`, `[]` or `>` and Markdown formats itself: lists, to-dos, tables, code, maths, pictures, links between notes.
- **Sketch.** A whiteboard inside a note, or as an `.excalidraw` file that excalidraw.com opens.
- **Draw.** A studio of its own, the whole window for the canvas: over a hundred brushes, each with a studio to change it, Photoshop brushes (`.abr`),
  layers with masks and 39 live effects, a colour disc with harmonies and palettes. The pen can be given weight, so lines come out calm; hold still
  at the end of one and it becomes a clean shape. Space moves the page, Ctrl+Space turns it, Shift+Space zooms; a tool's key held is that tool only
  while it is held. Ctrl+T moves, sets in perspective or warps; symmetry and perspective lines to draw by; PDF pages to draw on. Kept as `.ora`, which Krita and GIMP open.
- **Animate.** Pages as frames, with onion skin, holds and a background frame; out as GIF, moving PNG, MP4 or pictures (MP4 with ffmpeg on the computer).
- **Pose.** Put a mannequin or a 3D model of your own (PMX, PMD, VRM, glTF, FBX, OBJ, or the zip it came in) on the canvas and pull it into a pose
  right there, then draw over it. Models and poses stay on a shelf, to be dragged onto the canvas. A `.blend` file opens through your own Blender and
  changes here when you save it there. MoonNotes brings no characters; what you may do with a model is up to its maker, whose note is shown on import.
- **Bring your notes** from Obsidian, Logseq, SiYuan, iA Writer, Typora or any folder of Markdown; the originals are left alone.
- **Go back.** Every note keeps its earlier versions.
- **Sync, if you want it**, through a server of your own: see [cloud/selfhost](cloud/selfhost/README.md).
- **A command line**, `moonnotes`, reads and edits the same notes: see [skills/moonnotes](skills/moonnotes/SKILL.md).

<p align="center"><img src="docs/images/readme-write.webp" width="49%" alt="A long note with maths and a table"> <img src="docs/images/readme-board.webp" width="49%" alt="A board with pictures, boxes and arrows"></p>

## With the other FoolMoon apps

MoonNotes wears the look chosen in FoolMoon, and takes what MoonBrowser and MoonTerm send it: a page, a selection, a few lines of code. Its settings can be changed from FoolMoon's Settings too.
It is installed and updated from [FoolMoon](https://github.com/zaorenn/foolmoon-launcher) → Apps, and works the same without FoolMoon.

## Build

```powershell
cargo run --release
```

The repository keeps parts of the original for macOS, Linux and phones; MoonNotes is made and tried on Windows.

## Licence

[AGPL-3.0-or-later](LICENSE), with the additional terms in [NOTICE](NOTICE): use it, change it and pass it on, also for money, but give the
source of what you pass on or run for others under the same licence, say in it that it is based on MoonNotes by zaorenn, mark what you changed,
and give it a name and a logo of your own. Versions up to 0.2.15 stay MIT.

MoonNotes is made from [Quiet](https://github.com/s1dashu/quiet-md) by s1dashu, MIT; the copyright of that work stays
with its author. [NOTICE](NOTICE) says what was changed and left out, [THIRD_PARTY.md](THIRD_PARTY.md) what it carries from others.

---

## Türkçe

Bilgisayarında duran hızlı ve sade notlar: gerçek klasörler, yazarken kendini biçimleyen Markdown, notun içinde beyaz tahta,
katmanlı çizim.

- **Notların dosyadır**, seçtiğin klasörlerde durur. Hesap gerekmez; kullanım sayısı ya da hata raporu gönderilmez.
- **Çiz:** bütün pencere tuval. Yüzden fazla fırça ve her birini değiştiren fırça stüdyosu, Photoshop fırçaları (`.abr`), maskeli katmanlar, 39 canlı
  efekt, renk diski ve paletler. Kaleme ağırlık verilir, çizgi sakin çıkar; sonunda basılı bekleyince düzgün şekil olur. Boşluk kaydırır,
  Ctrl+Boşluk döndürür, Shift+Boşluk yakınlaştırır; basılı tutulan araç tuşu bırakınca öncekine döner. Ctrl+T ile oynat, perspektif ver ya da bük. Dosya `.ora`; Krita ve GIMP de açar.
- **Canlandır:** sayfalar kare olur; soğan zarı, kare süresi, arka plan karesi. GIF, hareketli PNG, MP4 ya da resim olarak verilir (MP4 için bilgisayarda ffmpeg gerekir).
- **Poz ver:** hazır mankeni ya da kendi 3D modelini (PMX, PMD, VRM, glTF, FBX, OBJ veya zip'i) tuvale koy, elinden tutup çek, üstüne çiz.
  Modeller ve pozlar kitaplıkta durur, tuvale sürüklenir. `.blend` dosyası kendi Blender'ınla açılır, orada kaydedince burada da değişir.
  MoonNotes karakter getirmez; modelle ne yapabileceğini yapımcısı belirler, notu içe alırken gösterilir.
- **Yaz, taşı:** tablolar, kod, matematik, resimler; Obsidian, Logseq ve başka uygulamalardan içe alma.
- **Geri dön:** her not eski hallerini saklar.
- **Eşitleme** istersen kendi sunucunla.
- FoolMoon'da seçtiğin görünümü giyer; MoonBrowser ve MoonTerm'den gönderdiklerini alır; ayarları FoolMoon'un Ayarlar'ından da değişir.

**Kurulum:** FoolMoon → Uygulamalar. **Lisans:** AGPL-3.0-or-later ve [NOTICE](NOTICE) dosyasındaki ek şartlar: kullanabilir, değiştirebilir ve dağıtabilirsin; dağıttığının
kaynağını aynı lisansla verir, MoonNotes üzerine kurulu olduğunu yazar, değiştirdiğini belirtir ve kendi adını ve logonu kullanırsın.
s1dashu'nun [Quiet](https://github.com/s1dashu/quiet-md) projesi üzerine kuruludur.
