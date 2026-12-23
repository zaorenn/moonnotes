//! Import from SiYuan: the app's side of `fdl_core::siyuan` — the text it writes
//! in the interface's language, one run shared by the Import menu and Import from Another App,
//! the toast that ends it, and the Import Report page listing what changed form.

use crate::model::{Block, BlockKind, Document, InlineDocLink, InlineKind, Marks, RichText};
use crate::settings::tr;
use fdl_core::siyuan::{self, Report};
use std::path::Path;

fn labels() -> siyuan::Labels {
    siyuan::Labels {
        attributes: tr("SiYuan attributes").into(),
        block: tr("Block").into(),
        name: tr("Attribute").into(),
        value: tr("Value").into(),
        document: tr("Document").into(),
        query: tr("SiYuan embed (its query results were not imported):").into(),
        note: tr("Document").into(),
        end: tr(" (end)").into(),
        links: tr(" (links)").into(),
    }
}

/// Imports the workspace, notebook or `.sy.zip` at `path` into `store`
/// under `parent`: one notebook as a folder, several inside one SiYuan
/// folder, with a Import Report page there when something changed form. What to
/// show (that page, else the folder), and what happened. Call it inside a batch.
pub(crate) fn import(store: &mut crate::store::Store, path: &Path, parent: Option<&str>) -> anyhow::Result<(Option<String>, Report)> {
    let src = siyuan::open(path)?;
    let parent = if src.notebooks.len() > 1 {
        let id = store.create_folder(tr("SiYuan"), parent)?;
        if parent.is_some() { let _ = store.set_parent(&id, parent); }
        Some(id)
    } else { parent.map(str::to_string) };
    let wrapped = src.notebooks.len() > 1;
    let report = siyuan::import(store, &src, parent.as_deref(), &labels(), &mut siyuan::DataTables)?;
    let top = if wrapped { parent } else { report.folders.first().cloned() };
    let page = if noteworthy(&report) && let Some(top) = &top { store.create_from_in(&report_page(&report), Some(top)).ok() } else { None };
    Ok((page.or(top), report))
}

/// Whether the import changed anything a reader would look for.
fn noteworthy(r: &Report) -> bool {
    !r.degraded.is_empty() || !r.block_refs.is_empty() || !r.broken_refs.is_empty() || !r.databases.is_empty() || !r.tables.is_empty() || r.queries > 0 || !r.missing_assets.is_empty() || !r.failed.is_empty() || r.flashcards > 0
}

/// The toast after an import: how many pages, and how many could not be
/// read (an error then). It stays one line; the report page, shown after
/// it, lists what changed form.
pub(crate) fn summary(r: &Report) -> (bool, String) {
    let mut text = crate::localized_count!(r.docs, "Copied {} SiYuan document; the originals stay as they were", "Copied {} SiYuan documents; the originals stay as they were", r.docs);
    if !r.failed.is_empty() { text.push_str(&crate::localized_count!(r.failed.len(), ", {} failed", ", {} failed", r.failed.len())); }
    (!r.failed.is_empty(), text)
}

/// What a degraded SiYuan type became, for the report.
fn degraded_name(key: &str) -> String {
    let fixed = match key {
        "kbd" => Some(tr("Keyboard keys (kbd) → inline code")),
        "sup / sub" => Some(tr("Superscript, subscript → plain text")),
        "inline-memo" => Some(tr("Inline memos → gray note after the text")),
        "file-annotation-ref" => Some(tr("PDF annotation references → plain text")),
        "NodeTabs" => Some(tr("Tabs → bold tab name with its content indented")),
        "NodeMindmap" => Some(tr("Mind maps → bulleted list")),
        "NodeHTMLBlock" => Some(tr("HTML blocks → HTML code blocks")),
        "NodeIFrame" => Some(tr("iframes → links")),
        "NodeWidget" => Some(tr("Widgets → links")),
        "NodeVideo" | "NodeAudio" => Some(tr("Video and audio without their file → links")),
        "NodeSuperBlock col" => Some(tr("Columns inside columns → one after another")),
        "NodeAttributeView" => Some(tr("Databases without their data → database ID")),
        "NodeFootnotesDef" | "NodeFootnotesRef" => Some(tr("Footnotes → [^n] text")),
        "NodeInlineHTML" => Some(tr("Inline HTML → text")),
        "NodeEmojiImg" => Some(tr("Custom emoji → text")),
        _ => None,
    };
    if let Some(s) = fixed { return s.to_string() }
    match key.strip_prefix("NodeCodeBlock ") {
        Some(lang) => crate::localized_format!("{} charts → code blocks", lang),
        None => crate::localized_format!("{} → its text or blocks", key),
    }
}

/// What of a database became the nearest database setting, for the report.
fn table_loss_name(key: &str) -> String {
    let fixed = match key {
        "template" => Some(tr("Template fields → the text they showed at import")),
        "location" => Some(tr("Location fields → text")),
        "date-range" => Some(tr("Dates with an end → the date and an “(end)” field after it")),
        "asset-link" => Some(tr("Web links in asset fields → a “(links)” field after it")),
        "bound-block" => Some(tr("Rows bound to a block that is not a document → their text only")),
        "relation-missing" => Some(tr("Relations to a database not imported → text")),
        "rollup-missing" => Some(tr("Rollups through such a relation → text")),
        "filter:group" => Some(tr("Filter groups mixing and/or → the outer group only")),
        "group-method" => Some(tr("Grouping by range or date → by value")),
        "conditional-colors" => Some(tr("Conditional colors → not kept")),
        "view:gallery" => Some(tr("Gallery views → grid views with tall rows")),
        "view:list" => Some(tr("List views → grid views")),
        "view:kanban" => Some(tr("Kanban views not grouped by a single select → grid views")),
        "view:calendar" => Some(tr("Calendar views without a date field → grid views")),
        _ => None,
    };
    if let Some(s) = fixed { return s.to_string() }
    if let Some(op) = key.strip_prefix("rollup:") { return crate::localized_format!("Rollup “{}” → listing every value", op) }
    if let Some(op) = key.strip_prefix("calc:") { return crate::localized_format!("Column calculation “{}” → not kept", op) }
    if let Some(op) = key.strip_prefix("filter:") { return crate::localized_format!("Filter condition “{}” → removed", op) }
    if let Some(ty) = key.strip_prefix("view:") { return crate::localized_format!("{} views → grid views", ty) }
    key.to_string()
}

/// SiYuan Import Report: what became something else, each reference that is
/// not a link to what it pointed at, the databases now tables.
fn report_page(r: &Report) -> Document {
    let h2 = |s: &str| Block::new(BlockKind::Heading { level: 2, seq_auto: false }, RichText::plain(s));
    let bullet = |t: RichText| Block::new(BlockKind::Bullet, t);
    let mut blocks = vec![Block::text(&crate::localized_count!(r.docs, "Imported {} document from SiYuan.", "Imported {} documents from SiYuan.", r.docs))];
    if !r.degraded.is_empty() {
        blocks.push(h2(tr("Content in the nearest form")));
        blocks.push(Block::text(tr("MoonNotes has no form for these, so they use the nearest one; their text is all there.")));
        for (k, n) in &r.degraded { blocks.push(bullet(RichText::plain(crate::localized_format!("{}: {}", degraded_name(k), n)))); }
    }
    let refs = |list: &[siyuan::Ref], out: &mut Vec<Block>| for x in list {
        let mut t = RichText::default();
        t.push(crate::editor::core::EQUATION, Marks { inline: Some(crate::docxml::to_inline(InlineKind::DocLink(InlineDocLink { id: x.page.clone(), title: x.doc.clone() }))), ..Default::default() });
        t.push(&format!("{}{}", tr(": "), x.text), Marks::default());
        out.push(bullet(t));
    };
    if !r.block_refs.is_empty() {
        blocks.push(h2(tr("Block references now linking to a heading or document")));
        blocks.push(Block::text(tr("These referenced one block in a document. MoonNotes links to documents and headings only, so they link to the nearest heading above the block, or to its document when there is none, and keep their text; those within the same document with no heading to link to stay text.")));
        refs(&r.block_refs, &mut blocks);
    }
    if !r.broken_refs.is_empty() {
        blocks.push(h2(tr("References without a target")));
        blocks.push(Block::text(tr("The block they referenced was not in what was imported; their text stays.")));
        refs(&r.broken_refs, &mut blocks);
    }
    if !r.tables.is_empty() {
        blocks.push(h2(tr("Databases now data tables")));
        blocks.push(Block::text(tr("Each database is now a data table file in its notebook’s folder, embedded where it was with its table and view. Fields, options, relations, rollups and each view’s filters, sorts and groups came along.")));
        for (_, names) in &r.tables { blocks.push(bullet(RichText::plain(names.join(tr(", "))))); }
        if !r.table_losses.is_empty() {
            blocks.push(Block::text(tr("Data tables have no counterpart for these, so they use the nearest one:")));
            for (k, n) in &r.table_losses { blocks.push(bullet(RichText::plain(crate::localized_format!("{}: {}", table_loss_name(k), n)))); }
        }
    }
    if !r.databases.is_empty() {
        blocks.push(h2(tr("Databases turned into static tables")));
        blocks.push(Block::text(tr("These databases could not become data table files, so each is an ordinary table where it was, showing what its view showed at import; it no longer updates.")));
        for d in &r.databases { blocks.push(bullet(RichText::plain(d))); }
    }
    if r.embeds + r.queries > 0 {
        blocks.push(h2(tr("Embeds")));
        if r.embeds > 0 { blocks.push(bullet(RichText::plain(crate::localized_count!(r.embeds, "{} embed by block ID is now a copy of its content", "{} embeds by block ID are now copies of their content", r.embeds)))); }
        if r.queries > 0 { blocks.push(bullet(RichText::plain(crate::localized_count!(r.queries, "{} query embed keeps its query; its results were not imported", "{} query embeds keep their queries; their results were not imported", r.queries)))); }
    }
    if !r.missing_assets.is_empty() {
        blocks.push(h2(tr("Images and files not found")));
        for a in &r.missing_assets { blocks.push(bullet(RichText::plain(a))); }
    }
    if !r.failed.is_empty() {
        blocks.push(h2(tr("Documents not imported")));
        for f in &r.failed { blocks.push(bullet(RichText::plain(f))); }
    }
    if r.flashcards > 0 {
        blocks.push(h2(tr("Flashcards")));
        blocks.push(Block::text(&crate::localized_count!(r.flashcards, "{} block was a flashcard in SiYuan. Its content is here; its deck and reviews were not imported, as MoonNotes has no flashcards.", "{} blocks were flashcards in SiYuan. Their content is here; their decks and reviews were not imported, as MoonNotes has no flashcards.", r.flashcards)));
    }
    if r.attributes > 0 {
        blocks.push(h2(tr("Attributes")));
        blocks.push(Block::text(&crate::localized_count!(r.attributes, "{} attribute (name, alias, memo, bookmark, tags and custom attributes) is listed under the folded “SiYuan attributes” heading at the end of its document.", "{} attributes (names, aliases, memos, bookmarks, tags and custom attributes) are listed under the folded “SiYuan attributes” heading at the end of their documents.", r.attributes)));
    }
    Document { title: RichText::plain(tr("SiYuan Import Report")), icon: None, cover: None, blocks, props: None, comments: vec![] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_page_lists_what_changed_form() {
        let mut r = Report { docs: 3, embeds: 1, queries: 2, attributes: 4, ..Default::default() };
        r.degraded.insert("kbd".into(), 5);
        r.degraded.insert("NodeCodeBlock echarts".into(), 1);
        r.block_refs.push(siyuan::Ref { doc: "甲".into(), page: "id-1".into(), text: "某段".into(), target: "20240101000000-aaaaaaa".into() });
        r.databases.push("书单".into());
        r.tables.push(("t-1".into(), vec!["项目".into(), "Members".into()]));
        r.table_losses.insert("calc:Median".into(), 1);
        r.table_losses.insert("view:gallery".into(), 2);
        let xml = crate::docxml::serialize(&report_page(&r));
        // In whichever language the run shows.
        for s in [degraded_name("kbd"), degraded_name("NodeCodeBlock echarts"), "<cite type=\"doc\" doc-id=\"id-1\" file-type=\"docx\">甲</cite>".into(), "某段".into(), "<li>书单</li>".into(), table_loss_name("calc:Median"), table_loss_name("view:gallery")] {
            assert!(xml.contains(&s), "{s}\n{xml}");
        }
        // Content in the nearest form, Block Quote, database, static Table, Embeds, Attribute.
        assert_eq!(xml.matches("<h2>").count(), 6, "{xml}");
        let (error, text) = summary(&r);
        assert!(!error && text.contains('3'), "{text}");
        let (error, text) = summary(&Report { docs: 2, failed: vec!["x".into()], ..Default::default() });
        assert!(error && text.contains('2') && text.contains('1'), "{text}");
        assert!(!noteworthy(&Report { docs: 1, attributes: 2, embeds: 1, ..Default::default() }));
    }
}
