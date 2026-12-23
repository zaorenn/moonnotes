//! Sample bases: a small project tracker with every kind of field and view
//! (devtools, screenshots, tests), and one big flat table for timing.

use super::field;
use super::model::*;
use super::ops::Doc;
use super::order;

const DAY: i64 = 86_400_000;

fn fld(b: &mut Base, name: &str, ty: FieldType) -> Field { Field { id: b.new_id(), name: name.into(), ty, opts: field::default_opts(ty), desc: String::new() } }

/// `f` with options of the given names and palette slots.
fn choices(b: &mut Base, mut f: Field, names: &[(&str, u8)]) -> Field {
    for (n, color) in names { f.opts.options.push(SelectOption { id: b.new_id(), name: n.to_string(), color: *color }); }
    f
}

fn pick(f: &Field, names: &[&str]) -> Value { Value::Select(names.iter().filter_map(|n| f.option_named(n)).map(|o| o.id).collect()) }

fn text(s: &str) -> Value { Value::Text(s.to_string()) }

const PEOPLE: &[(&str, u8)] = &[("Alex", 0), ("Mia", 2), ("Sam", 4), ("Noah", 6), ("Ella", 8)];
const TAGS: &[(&str, u8)] = &[("Design", 1), ("Development", 3), ("Testing", 5), ("Docs", 7), ("Operations", 9), ("Urgent", 0)];

/// (Project Name, stage, project owner, start Date in days from today)
const PROJECTS: &[(&str, &str, &str, i64)] = &[
    ("Website redesign", "In progress", "Mia", -60), ("Mobile app 2.0", "In progress", "Alex", -45), ("Data platform migration", "Planning", "Sam", 10),
    ("Customer success program", "Live", "Ella", -120), ("Annual brand event", "In progress", "Noah", -20), ("Internal tools merge", "Paused", "Sam", -90),
];

/// (Task Name, its project's row)
const TASKS: &[(&str, usize)] = &[
    ("Map the current pages", 0), ("Home page visuals", 0), ("Rewrite product copy", 0), ("Responsive layout", 0), ("SEO check and fixes", 0), ("Pre-launch review", 0), ("Redirect old links", 0),
    ("Requirements review", 1), ("New sign-in flow", 1), ("Push notifications", 1), ("Offline cache plan", 1), ("Dark mode", 1), ("App store assets", 1), ("Staged release plan", 1), ("Crash rate monitoring", 1),
    ("Inventory and capacity review", 2), ("Migration design", 2), ("Clean-up script for old data", 2), ("Double-write check", 2), ("Switch-over rehearsal", 2), ("Rollback plan", 2),
    ("Customer tiers", 3), ("Onboarding course", 3), ("Health dashboard", 3), ("Renewal reminders", 3), ("Satisfaction calls", 3), ("Help center redesign", 3),
    ("Event theme and budget", 4), ("Confirm venue and vendors", 4), ("Guest invitations", 4), ("Promotional design", 4), ("Social media schedule", 4), ("On-site rehearsal", 4), ("Event wrap-up report", 4),
    ("Tool usage survey", 5), ("Single sign-on", 5), ("Merge approval flows", 5), ("Move the knowledge base", 5), ("Old system shutdown notice", 5), ("Permissions review", 5),
];

/// A project tracker around `now` (wall-clock milliseconds): “Project Task”,
/// 40 records over every field type but Attachment, in four views (Table, grouped
/// by Status with a filter and a sort, Kanban), linked both ways to
/// “Project”, which counts and sums its tasks. The same `now` gives the same base.
pub fn demo(now: i64) -> Base {
    use FieldType::*;
    let today = now.div_euclid(DAY) * DAY;
    // the same ids for the same `now`; a file gets a generator of its own when it is read
    let mut b = Base { ids: IdGen::seeded(now as u64), ..Default::default() };
    let (tasks, projects) = (b.new_id(), b.new_id());

    let name = fld(&mut b, "Task", Text);
    let status = { let f = fld(&mut b, "Status", SingleSelect); choices(&mut b, f, &[("Not started", 9), ("In progress", 4), ("Done", 2), ("Shelved", 0)]) };
    let tags = { let f = fld(&mut b, "Tags", MultiSelect); choices(&mut b, f, TAGS) };
    let owner = { let f = fld(&mut b, "Owner", Person); choices(&mut b, f, PEOPLE) };
    let start = fld(&mut b, "Start", Date);
    let due = fld(&mut b, "Due", Date);
    let mut hours = fld(&mut b, "Hours", Number);
    hours.opts.precision = Some(1);
    let budget = fld(&mut b, "Budget", Currency);
    let progress = fld(&mut b, "Progress", Progress);
    let priority = fld(&mut b, "Priority", Rating);
    let late = fld(&mut b, "Late", Checkbox);
    let url = fld(&mut b, "Reference", Url);
    let mut project = fld(&mut b, "Project", Link);
    let mut lead = fld(&mut b, "Project owner", Lookup);
    let mut left = fld(&mut b, "Days left", Formula);
    left.opts.formula = "DATEDIF(TODAY(), {Due}, \"D\")".into();
    let mut spent = fld(&mut b, "Budget spent", Formula);
    spent.opts.formula = "{Budget} * {Progress}".into();
    spent.opts.precision = Some(2);
    let mut no = fld(&mut b, "No.", AutoNumber);
    no.opts.prefix = "T-".into();
    let created = fld(&mut b, "Created", CreatedTime);

    let pname = fld(&mut b, "Name", Text);
    let stage = { let f = fld(&mut b, "Stage", SingleSelect); choices(&mut b, f, &[("Planning", 9), ("In progress", 4), ("Live", 2), ("Paused", 0)]) };
    let plead = { let f = fld(&mut b, "Project owner", Person); choices(&mut b, f, PEOPLE) };
    let kickoff = fld(&mut b, "Kickoff", Date);
    let mut ptasks = fld(&mut b, "Tasks", Link);
    let mut count = fld(&mut b, "Task count", Lookup);
    let mut total = fld(&mut b, "Total budget", Lookup);
    project.opts = FieldOpts { link_table: Some(projects), single: true, back: Some(ptasks.id), ..Default::default() };
    ptasks.opts = FieldOpts { link_table: Some(tasks), back: Some(project.id), ..Default::default() };
    lead.opts = FieldOpts { via: Some(project.id), target: Some(plead.id), ..Default::default() };
    count.opts = FieldOpts { via: Some(ptasks.id), target: Some(name.id), rollup: Rollup::Count, ..Default::default() };
    total.opts = FieldOpts { via: Some(ptasks.id), target: Some(budget.id), rollup: Rollup::Sum, precision: Some(2), style: NumberStyle::Thousands, ..Default::default() };

    let mut task_rows = vec![];
    for (i, (title, p)) in TASKS.iter().enumerate() {
        let n = i as i64;
        let state = match i % 10 { 0 | 4 | 8 => "Done", 1 | 2 | 5 | 9 => "In progress", 3 | 6 => "Not started", _ => "Shelved" };
        let begins = today + (n * 2 - 50) * DAY;
        let ends = begins + (4 + n * 7 % 11) * DAY;
        let done = match state { "Done" => 1., "Not started" => 0., "Shelved" => 0.3, _ => (10 + n * 13 % 80) as f64 / 100. };
        let made = now - (45 - n) * DAY - n * 37 * 60_000;
        let mut r = Record { id: i as u64 + 1, created: made, modified: made + (n % 9 + 1) * 3_600_000, auto: i as u64 + 1, ..Default::default() };
        r.set(name.id, text(title));
        r.set(status.id, pick(&status, &[state]));
        r.set(tags.id, pick(&tags, &if i % 4 == 0 { vec![TAGS[i % 6].0, TAGS[(i + 2) % 6].0] } else { vec![TAGS[i % 6].0] }));
        r.set(owner.id, pick(&owner, &if i % 7 == 0 { vec![PEOPLE[i % 5].0, PEOPLE[(i + 3) % 5].0] } else { vec![PEOPLE[i % 5].0] }));
        r.set(start.id, Value::Date(begins));
        r.set(due.id, Value::Date(ends));
        r.set(hours.id, Value::Number(4. + (n * 5 % 36) as f64 + if i % 3 == 0 { 0.5 } else { 0. }));
        r.set(budget.id, Value::Number((2000 + n * 1700 % 18000) as f64));
        r.set(progress.id, Value::Number(done));
        r.set(priority.id, Value::Number((1 + n * 3 % 5) as f64));
        r.set(late.id, Value::Bool(ends < today && state != "Done"));
        if i % 3 == 1 { r.set(url.id, text(&format!("https://example.com/docs/task-{}", i + 1))); }
        r.set(project.id, Value::Links(vec![*p as u64 + 1]));
        task_rows.push(r);
    }
    let mut project_rows = vec![];
    for (i, (title, phase, who, offset)) in PROJECTS.iter().enumerate() {
        let made = now - (130 - i as i64 * 3) * DAY;
        let mut r = Record { id: i as u64 + 1, created: made, modified: made + DAY, auto: i as u64 + 1, ..Default::default() };
        r.set(pname.id, text(title));
        r.set(stage.id, pick(&stage, &[phase]));
        r.set(plead.id, pick(&plead, &[who]));
        r.set(kickoff.id, Value::Date(today + offset * DAY));
        r.set(ptasks.id, Value::Links(TASKS.iter().enumerate().filter(|(_, t)| t.1 == i).map(|(k, _)| k as u64 + 1).collect()));
        project_rows.push(r);
    }

    let shelved = Filter { all: true, conds: vec![Cond { field: status.id, op: FilterOp::IsNot, value: "Shelved".into(), date: DateRef::Exact }] };
    let overdue = Filter { all: true, conds: vec![Cond { field: late.id, op: FilterOp::Is, value: "true".into(), date: DateRef::Exact }] };
    let view = |b: &mut Base, name: &str, kind: ViewKind, opts: ViewOpts| View { id: b.new_id(), name: name.into(), kind, opts };
    let views = vec![
        view(&mut b, "All tasks", ViewKind::Grid, ViewOpts { frozen: 1, widths: [(name.id, 260.), (left.id, 110.), (priority.id, 130.)].into_iter().collect(), ..Default::default() }),
        view(&mut b, "By status", ViewKind::Grid, ViewOpts {
            frozen: 1,
            hidden: [url.id, created.id, no.id].into_iter().collect(),
            filter: shelved,
            sorts: vec![SortBy { field: due.id, desc: false }],
            groups: vec![SortBy { field: status.id, desc: false }],
            stats: [(name.id, Stat::Count), (hours.id, Stat::Sum), (budget.id, Stat::Sum), (progress.id, Stat::Average)].into_iter().collect(),
            colors: vec![ColorRule { filter: overdue, color: 0 }],
            ..Default::default()
        }),
        view(&mut b, "Board", ViewKind::Kanban, ViewOpts { frozen: 1, stack: Some(status.id), hidden: [url.id, created.id, no.id, spent.id, lead.id].into_iter().collect(), ..Default::default() }),
    ];
    // the records keep the small ids the links above name; their keys number them in order
    order::repair(&mut task_rows);
    order::repair(&mut project_rows);
    let project_views = vec![view(&mut b, "Table", ViewKind::Grid, ViewOpts { frozen: 1, ..Default::default() })];
    b.tables.push(Table {
        id: tasks, name: "Project tasks".into(),
        fields: vec![name, status, tags, owner, start, due, hours, budget, progress, priority, late, url, project, lead, left, spent, no, created],
        next_auto: task_rows.len() as u64 + 1, records: task_rows, views,
    });
    b.tables.push(Table {
        id: projects, name: "Projects".into(), fields: vec![pname, stage, plead, kickoff, ptasks, count, total],
        next_auto: project_rows.len() as u64 + 1, records: project_rows, views: project_views,
    });
    Doc::new(b).base
}

const ADJECTIVES: &[&str] = &["Annual", "Quarterly", "Urgent", "Regular", "Pilot", "Overseas", "Eastern", "Online", "Internal", "Key"];
const NOUNS: &[&str] = &["purchase order", "follow-up", "shipment", "contract", "ticket", "expense claim", "stock count", "schedule", "quote request", "acceptance"];
const NOTES: &[&str] = &["Confirmed with them, waiting for a reply", "Resubmit with more material", "On plan", "Amounts differ, finance to check", "Client wants it earlier, arranged", "None"];

/// One table of `rows` records and 12 fields of the common types, filled
/// from a fixed seed: the same base every time (timing, stress tests).
pub fn large(rows: usize) -> Base {
    use FieldType::*;
    let mut b = Base { ids: IdGen::seeded(0x5EED), ..Default::default() };
    let id = b.new_id();
    let name = fld(&mut b, "Name", Text);
    let status = { let f = fld(&mut b, "Status", SingleSelect); choices(&mut b, f, &[("To do", 9), ("Doing", 4), ("Done", 2), ("Canceled", 0), ("Archived", 7)]) };
    let tags = { let f = fld(&mut b, "Tags", MultiSelect); choices(&mut b, f, &[("A", 0), ("B", 1), ("C", 2), ("D", 3), ("E", 4), ("F", 5), ("G", 6), ("H", 7)]) };
    let owner = { let f = fld(&mut b, "Owner", Person); choices(&mut b, f, PEOPLE) };
    let day = fld(&mut b, "Date", Date);
    let amount = fld(&mut b, "Amount", Number);
    let price = fld(&mut b, "Price", Currency);
    let progress = fld(&mut b, "Progress", Progress);
    let rating = fld(&mut b, "Rating", Rating);
    let done = fld(&mut b, "Finished", Checkbox);
    let url = fld(&mut b, "Link", Url);
    let note = fld(&mut b, "Notes", Text);
    let view = View { id: b.new_id(), name: "Table".into(), kind: ViewKind::Grid, opts: ViewOpts { frozen: 1, ..Default::default() } };

    // xorshift
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut rnd = |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % n as u64) as usize };
    let epoch = field::date_ms(2026, 1, 1, 8, 0);
    let opt = |f: &Field, i: usize| f.opts.options[i % f.opts.options.len()].id;
    let mut records = Vec::with_capacity(rows);
    for i in 0..rows {
        let made = epoch + i as i64 * 60_000;
        let mut r = Record { id: i as u64 + 1, created: made, modified: made + rnd(86_400) as i64 * 1000, auto: i as u64 + 1, ..Default::default() };
        r.cells.reserve(12);
        r.set(name.id, Value::Text(format!("{}{} {}", ADJECTIVES[rnd(10)], NOUNS[rnd(10)], i + 1)));
        r.set(status.id, Value::Select(vec![opt(&status, rnd(5))]));
        let (a, c) = (rnd(8), rnd(8));
        r.set(tags.id, Value::Select(if a == c { vec![opt(&tags, a)] } else { vec![opt(&tags, a), opt(&tags, c)] }));
        r.set(owner.id, Value::Select(vec![opt(&owner, rnd(5))]));
        r.set(day.id, Value::Date(epoch - 8 * 3_600_000 + rnd(730) as i64 * DAY));
        r.set(amount.id, Value::Number(rnd(10_000) as f64));
        r.set(price.id, Value::Number(rnd(10_000_000) as f64 / 100.));
        r.set(progress.id, Value::Number(rnd(101) as f64 / 100.));
        r.set(rating.id, Value::Number(1. + rnd(5) as f64));
        r.set(done.id, Value::Bool(rnd(2) == 0));
        if rnd(4) == 0 { r.set(url.id, Value::Text(format!("https://example.com/item/{}", i + 1))); }
        if rnd(3) != 0 { r.set(note.id, text(NOTES[rnd(NOTES.len())])); }
        records.push(r);
    }
    order::repair(&mut records);
    b.tables.push(Table { id, name: "Large table".into(), fields: vec![name, status, tags, owner, day, amount, price, progress, rating, done, url, note], next_auto: rows as u64 + 1, records, views: vec![view] });
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::sqlite;

    const NOW: i64 = 1_795_000_000_000;

    #[test]
    fn demo_is_whole_and_the_same_every_time() {
        let b = demo(NOW);
        assert_eq!(b, demo(NOW));
        let (t, p) = (&b.tables[0], &b.tables[1]);
        assert_eq!((t.name.as_str(), t.records.len(), t.fields.len(), p.name.as_str(), p.records.len()), ("Project tasks", 40, 18, "Projects", 6));
        assert_eq!(t.views.iter().map(|v| v.kind).collect::<Vec<_>>(), [ViewKind::Grid, ViewKind::Grid, ViewKind::Kanban]);
        // every type the picker has but Attachment and Note (which need files beside the table)
        for ty in FieldType::ALL.iter().filter(|ty| !matches!(ty, FieldType::Attachment | FieldType::Phone | FieldType::Email | FieldType::Location | FieldType::Barcode | FieldType::ModifiedTime | FieldType::Note)) {
            assert!(t.fields.iter().chain(&p.fields).any(|f| f.ty == *ty), "{ty:?}");
        }
        // names the file can carry, ids all different
        assert!(b.tables.iter().all(|t| crate::table::sqlite_name_ok(&t.name) && t.fields.iter().all(|f| crate::table::sqlite_name_ok(&f.name))));
        let mut ids: Vec<u64> = b.tables.iter().flat_map(|t| t.fields.iter().flat_map(|f| f.opts.options.iter().map(|o| o.id).chain([f.id])).chain(t.views.iter().map(|v| v.id)).chain([t.id])).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert!(ids.len() == n && ids.iter().all(|i| (1..ID_LIMIT).contains(i)));
        // the two sides of the link agree, and the lookups computed
        let (link, back) = (t.field_named("Project").unwrap(), p.field_named("Tasks").unwrap());
        for r in &t.records {
            let Value::Links(l) = r.get(link.id) else { panic!("task {} has no project", r.id) };
            assert!(matches!(p.record(l[0]).unwrap().get(back.id), Value::Links(ids) if ids.contains(&r.id)));
            assert!(!r.get(t.field_named("Project owner").unwrap().id).is_empty());
            assert_eq!(r.get(t.field_named("No.").unwrap().id), &Value::Number(r.auto as f64));
        }
        let counted: f64 = p.records.iter().filter_map(|r| r.get(p.field_named("Task count").unwrap().id).as_number()).sum();
        assert_eq!(counted, 40.);
        let summed: f64 = p.records.iter().filter_map(|r| r.get(p.field_named("Total budget").unwrap().id).as_number()).sum();
        assert_eq!(summed, t.records.iter().filter_map(|r| r.get(t.field_named("Budget").unwrap().id).as_number()).sum::<f64>());
        // every status has tasks, some are late
        let status = t.field_named("Status").unwrap();
        for o in &status.opts.options { assert!(t.records.iter().any(|r| r.get(status.id) == &Value::Select(vec![o.id])), "{}", o.name); }
        assert!(t.records.iter().any(|r| r.get(t.field_named("Late").unwrap().id) == &Value::Bool(true)));
        // dates sit around `now`
        let due = t.field_named("Due").unwrap().id;
        assert!(t.records.iter().any(|r| matches!(r.get(due), Value::Date(d) if *d < NOW)) && t.records.iter().any(|r| matches!(r.get(due), Value::Date(d) if *d > NOW)));
    }

    #[test]
    fn large_is_the_size_asked() {
        let b = large(1000);
        assert_eq!(b, large(1000));
        assert_eq!((b.tables.len(), b.tables[0].records.len(), b.tables[0].fields.len(), b.tables[0].next_auto), (1, 1000, 12, 1001));
        assert_eq!(large(0).tables[0].records.len(), 0);
        assert_eq!(large(10).tables[0].records, b.tables[0].records[..10]);
    }

    #[test]
    fn samples_round_trip_through_the_file() {
        let dir = crate::vfs::TestDir::new("moonnotes-table-sample");
        let _ = std::fs::remove_dir_all(&dir);
        for (name, base) in [("demo.sqlite", demo(NOW)), ("large.sqlite", large(1000))] {
            let path = dir.join(name);
            sqlite::create(&path, &base).unwrap();
            assert_eq!(Doc::new(sqlite::load(&path).unwrap()).base, Doc::new(base).base);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
