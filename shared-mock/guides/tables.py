#!/usr/bin/env python3
"""Make the guides' database files with the moonnotes CLI, from the lists below.

usage: python3 shared-mock/guides/tables.py path/to/moonnotes

  src/07a-reading-list.sqlite
      the example: 20 books, one field of each type a database offers (Link and
      Lookup reach into another table, which a file of one table has not)
  src/07b-guide-index.sqlite
      a table of the guides themselves: each record's note cell points at its
      guide, written `{{doc:key}}` here and made a path by build.py
  assets/tables/reading-week.sqlite
      the small table embedded in the Databases guide (`<datatable src=…>`): its
      table and view names are written there too, keep them in step

They are binary files: build.py copies them as they are. The attachment a
book carries is a file of the guides' assets (assets/reading/).
"""
import atexit, json, shutil, sqlite3, subprocess, sys, tempfile
from pathlib import Path

here = Path(__file__).resolve().parent
assert len(sys.argv) == 2, __doc__
moonnotes = sys.argv[1]
lib = tempfile.mkdtemp()
atexit.register(shutil.rmtree, lib, True)
subprocess.run([moonnotes, "ls"], env={"MOONNOTES_HOME": lib, "PATH": "/usr/bin:/bin"}, check=True, capture_output=True)  # makes it a library
def q(*args, rows=None):
    subprocess.run([moonnotes, "--library", lib, *args], input=json.dumps(rows, ensure_ascii=False) if rows else None, text=True, check=True, capture_output=True)

def make(out, title, view, fields, rows):
    """fields: (name, type, extra CLI args); the first is the table's title field."""
    q("new", title, "--kind", "table", "--fields", fields[0][0])
    q("table", "view", "rename", title, "Grid view", view)
    for name, ty, *extra in fields[1:]: q("table", "field", "add", title, name, "--type", ty, *extra)
    q("table", "add", title, "--rows", "-", rows=[{k: str(v) for k, v in zip([f[0] for f in fields], r) if v != ""} for r in rows])
    shutil.copyfile(Path(lib) / f"{title}.sqlite", out)

# The reading list's fields, by type; its rows give them in this order, up to Files.
TYPES = ["text", "text", "single_select", "multi_select", "rating", "progress", "text", "date", "date", "number", "formula",
         "currency", "number", "checkbox", "barcode", "url", "location", "person", "email", "phone", "attachment",
         "note", "auto_number", "created_time", "modified_time"]
def reading(out, title, view, names, statuses, money, rows):
    n = dict(zip(["book", "author", "status", "genres", "rating", "progress", "notes", "started", "finished", "pages", "left",
                  "price", "discount", "owned", "isbn", "wiki", "bought", "lent", "email", "phone", "files"], names))
    extra = {"status": ["--options", ",".join(statuses)], "rating": ["--format", "stars=5"], "pages": ["--format", "thousands"],
             "left": ["--formula", f"MAX({{{n['pages']}}} - ROUND({{{n['pages']}}} * {{{n['progress']}}}, 0), 0)", "--format", "0"],
             "price": ["--format", f"currency={money}"], "discount": ["--format", "percent"]}
    keys = list(n) + ["note", "no", "added", "updated"]
    fields = [(nm, ty, *extra.get(k, [])) for k, nm, ty in zip(keys, names, TYPES)]
    make(out, title, view, fields, [r[:10] + ("",) + r[10:] for r in rows])  # the formula column takes no value

W = "https://en.wikipedia.org/wiki/"
# book, author, status, genres, rating, progress, notes, started, finished, pages, price, discount, owned, isbn, wiki, bought at, lent to, email, phone, files
EN = [
    ("Thinking, Fast and Slow", "Daniel Kahneman", "Finished", "Psychology, Decisions", 5, 100, "Familiarity can feel like understanding: pause before deciding when the stakes are high.", "2026-01-04", "2026-02-10", 499, 18, "", "true", "9780374533557", W + "Thinking,_Fast_and_Slow", "Harbor Street Books, Boston", "Alex", "alex@example.com", "+1 555-0134", ""),
    ("The Design of Everyday Things", "Don Norman", "Finished", "Design", 4, 100, "A door that needs a sign is a design problem.", "2026-02-12", "2026-03-01", 368, 19.99, 20, "true", "9780465050659", W + "The_Design_of_Everyday_Things", "Harbor Street Books, Boston", "", "", "", ".assets/guides/reading/design-highlights.md"),
    ("The Mythical Man-Month", "Fred Brooks", "Reading", "Software", "", 35, "Next: chapter two.", "2026-11-02", "", 336, 34.99, "", "true", "9780201835953", W + "The_Mythical_Man-Month", "", "", "", "", ""),
    ("How to Take Smart Notes", "Sönke Ahrens", "Not started", "Writing, Productivity", "", "", "", "", "", 178, 15.99, "", "false", "", "", "", "", "", "", ""),
    ("Sapiens", "Yuval Noah Harari", "Finished", "History", 4, 100, "Shared stories let strangers cooperate.", "2026-03-05", "2026-04-02", 464, 22, 30, "true", "9780062316097", W + "Sapiens:_A_Brief_History_of_Humankind", "Corner Books, Portland", "Sam", "sam@example.com", "+1 555-0178", ""),
    ("Atomic Habits", "James Clear", "Finished", "Productivity, Psychology", 3, 100, "Make the habit obvious, attractive, easy and satisfying.", "2026-04-06", "2026-04-20", 320, 27, "", "true", "9780735211292", "", "Corner Books, Portland", "", "", "", ""),
    ("Deep Work", "Cal Newport", "Reading", "Productivity", "", 60, "Block two mornings a week for focus.", "2026-10-18", "", 296, 16.99, 15, "true", "9781455586691", "", "", "", "", "", ""),
    ("The Pragmatic Programmer", "David Thomas, Andrew Hunt", "Reading", "Software", "", 20, "", "2026-11-10", "", 352, 49.99, "", "true", "9780135957059", "", "", "", "", "", ""),
    ("Clean Code", "Robert C. Martin", "Gave up", "Software", 2, 40, "Useful rules, applied too strictly for my taste.", "2026-05-03", "", 464, 39.99, "", "true", "9780132350884", "", "", "", "", "", ""),
    ("Dune", "Frank Herbert", "Finished", "Fiction, Science fiction", 5, 100, "Read the appendices too.", "2026-06-01", "2026-06-28", 896, 10.99, "", "true", "9780441013593", W + "Dune_(novel)", "", "", "", "", ""),
    ("Nineteen Eighty-Four", "George Orwell", "Finished", "Fiction, Classics", 5, 100, "", "2026-07-02", "2026-07-12", 328, 9.99, "", "true", "9780451524935", W + "Nineteen_Eighty-Four", "", "", "", "", ""),
    ("To Kill a Mockingbird", "Harper Lee", "Not started", "Fiction, Classics", "", "", "", "", "", 336, 8.99, "", "false", "9780061120084", W + "To_Kill_a_Mockingbird", "", "", "", "", ""),
    ("The Little Prince", "Antoine de Saint-Exupéry", "Finished", "Fiction, Classics", 5, 100, "What is essential is invisible to the eye.", "2026-07-20", "2026-07-21", 96, 12.99, "", "true", "9780156012195", W + "The_Little_Prince", "", "", "", "", ""),
    ("Educated", "Tara Westover", "Not started", "Memoir", "", "", "Recommended by the book club.", "", "", 352, 18, "", "false", "9780399590504", W + "Educated_(memoir)", "", "", "", "", ""),
    ("The Elements of Style", "William Strunk Jr., E. B. White", "Finished", "Writing", 4, 100, "Omit needless words.", "2026-08-03", "2026-08-05", 105, 9.95, "", "true", "", W + "The_Elements_of_Style", "", "", "", "", ""),
    ("Gödel, Escher, Bach", "Douglas Hofstadter", "Reading", "Mathematics, Philosophy", "", 10, "Slow going; one dialogue a week.", "2026-09-01", "", 777, 24.99, "", "true", "", W + "G%C3%B6del,_Escher,_Bach", "", "", "", "", ""),
    ("A Brief History of Time", "Stephen Hawking", "Not started", "Science", "", "", "", "", "", 212, 18, 25, "false", "", W + "A_Brief_History_of_Time", "", "", "", "", ""),
    ("The Old Man and the Sea", "Ernest Hemingway", "Finished", "Fiction, Classics", 4, 100, "", "2026-08-15", "2026-08-17", 127, 11, "", "true", "", W + "The_Old_Man_and_the_Sea", "", "", "", "", ""),
    ("Meditations", "Marcus Aurelius", "Reading", "Philosophy", "", 45, "A few pages before bed.", "2026-10-01", "", 304, 10, "", "true", "", W + "Meditations", "", "", "", "", ""),
    ("The Art of Learning", "Josh Waitzkin", "Not started", "Psychology", "", "", "", "", "", 288, 17, "", "false", "", "", "", "", "", "", ""),
]
reading(here / "src" / "07a-reading-list.sqlite", "Reading list", "All books",
        ["Book", "Author", "Status", "Genres", "Rating", "Progress", "Notes", "Started", "Finished", "Pages", "Pages left",
         "Price", "Discount", "Owned", "ISBN", "Wikipedia", "Bought at", "Lent to", "Email", "Phone", "Files",
         "Reading notes", "No.", "Added", "Last modified"],
        ["Not started", "Reading", "Finished", "Gave up"], "$", EN)

# The guides as records, their note field second: a key of build.py's KEYS per record.
def index(out, title, view, names, folders, kinds, rows):
    fields = [(names[0], "text"), (names[1], "note"), (names[2], "single_select", "--options", ",".join(folders)),
              (names[3], "single_select", "--options", ",".join(kinds)), (names[4], "number"), (names[5], "number"),
              (names[6], "checkbox"), (names[7], "multi_select")]
    make(out, title, view, fields, [(r[0], "") + r[2:] for r in rows])
    db = sqlite3.connect(out)
    for (rid, topic), r in zip(db.execute(f'SELECT id, "{names[0]}" FROM "{title}" ORDER BY _order, id').fetchall(), rows):
        assert topic == r[0]
        db.execute(f'UPDATE "{title}" SET "{names[1]}" = ? WHERE id = ?', ("{{doc:%s}}" % r[1], rid))
    # wide enough for a guide's title
    ids = dict(db.execute("SELECT name, id FROM _fields").fetchall())
    (vid, config), = db.execute("SELECT id, config FROM _views").fetchall()
    config = json.loads(config)
    config["widths"] = {str(ids[n]): w for n, w in zip(names, [160, 320, 140, 130, 90, 90, 80, 200])}
    db.execute("UPDATE _views SET config = ? WHERE id = ?", (json.dumps(config, ensure_ascii=False, separators=(",", ":")), vid))
    db.commit()
    db.close()
# topic, guide, folder, type, order, minutes, read, covers
INDEX_EN = [
    ("Start here", "welcome", "Home", "Document", 1, 4, "true", "Basics"),
    ("Writing", "writing", "Documents", "Document", 2, 9, "", "Text"),
    ("Tables and code", "tables", "Documents", "Document", 3, 8, "", "Tables, Code"),
    ("Images and files", "media", "Documents", "Document", 4, 3, "", "Images, Files"),
    ("Markdown", "markdown", "Markdown files", "Document", 5, 4, "", "Markdown"),
    ("A Markdown file", "md-example", "Markdown files", "Markdown file", 6, 1, "", "Markdown"),
    ("Boards", "boards", "Boards", "Document", 7, 8, "", "Boards"),
    ("Databases", "data-tables", "Databases", "Document", 8, 3, "", "Databases"),
    ("Organize and search", "organize", "Everyday use", "Document", 9, 7, "", "Folders, Search"),
    ("Import and back up", "data", "Everyday use", "Document", 10, 5, "", "Import, Backup"),
    ("Themes and shortcuts", "personalize", "Everyday use", "Document", 11, 4, "", "Themes, Shortcuts"),
]
index(here / "src" / "07b-guide-index.sqlite", "Guide index", "All guides",
      ["Topic", "Guide", "Folder", "Type", "Order", "Minutes", "Read", "Covers"],
      ["Home", "Documents", "Markdown files", "Boards", "Databases", "Everyday use"], ["Document", "Markdown file"], INDEX_EN)

# The small table the Databases guide shows inside its page.
make(here / "assets" / "tables" / "reading-week.sqlite", "This week", "All sessions",
     [("Book", "text"), ("Day", "date"), ("Minutes", "number"), ("Mood", "single_select", "--options", "Focused,Calm,Tired")],
     [("The Mythical Man-Month", "2026-11-23", 40, "Focused"), ("Deep Work", "2026-11-24", 25, "Tired"),
      ("Meditations", "2026-11-25", 15, "Calm"), ("Gödel, Escher, Bach", "2026-11-26", 50, "Focused")])
