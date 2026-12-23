//! The functions of the 公式 language: names, how many arguments each takes,
//! and the lines the editor's list shows. What they compute is in `eval`.

use super::FnDoc;

/// No upper limit on the arguments.
const ANY: u8 = u8::MAX;

macro_rules! functions {
    ($($group:literal { $($id:ident($min:expr, $max:expr) $sig:literal $desc:literal;)* })*) => {
        /// A function, by its (upper-case) name.
        #[allow(clippy::upper_case_acronyms, clippy::enum_variant_names, non_camel_case_types)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum F { $($($id,)*)* }
        static DOCS: &[FnDoc] = &[$($(FnDoc { name: stringify!($id), group: $group, sig: $sig, desc: $desc },)*)*];
        static ARITY: &[(F, u8, u8)] = &[$($((F::$id, $min, $max),)*)*];
    };
}

functions! {
    "Logic" {
        IF(2, 3) "IF(condition, value if true, [value if false])" "One value when the condition holds, the other when it does not";
        IFS(2, ANY) "IFS(condition 1, value 1, [condition 2, value 2, …])" "The value of the first condition that holds";
        SWITCH(3, ANY) "SWITCH(expression, match 1, value 1, …, [default])" "The value of the match the expression equals, the default when none does";
        AND(1, ANY) "AND(condition 1, [condition 2, …])" "True when every condition holds";
        OR(1, ANY) "OR(condition 1, [condition 2, …])" "True when any condition holds";
        XOR(1, ANY) "XOR(condition 1, [condition 2, …])" "True when an odd number of conditions hold";
        NOT(1, 1) "NOT(condition)" "The opposite of a condition";
        TRUE(0, 0) "TRUE()" "The value true";
        FALSE(0, 0) "FALSE()" "The value false";
        IFERROR(1, 2) "IFERROR(value, [value on error])" "The value, or another when it is an error";
        ISERROR(1, 1) "ISERROR(value)" "Whether a value is an error";
        ISBLANK(1, 1) "ISBLANK(value)" "Whether a value is empty";
        IFBLANK(2, 2) "IFBLANK(value, value when empty)" "The value, or another when it is empty";
        ISNUMBER(1, 1) "ISNUMBER(value)" "Whether a value is a number";
        ISTEXT(1, 1) "ISTEXT(value)" "Whether a value is text";
    }
    "Numbers" {
        SUM(1, ANY) "SUM(number 1, [number 2, …])" "The sum";
        AVERAGE(1, ANY) "AVERAGE(number 1, [number 2, …])" "The average";
        MAX(1, ANY) "MAX(number 1, [number 2, …])" "The largest (dates too)";
        MIN(1, ANY) "MIN(number 1, [number 2, …])" "The smallest (dates too)";
        MEDIAN(1, ANY) "MEDIAN(number 1, [number 2, …])" "The median";
        PRODUCT(1, ANY) "PRODUCT(number 1, [number 2, …])" "All of them multiplied";
        COUNT(1, ANY) "COUNT(value 1, [value 2, …])" "How many are numbers";
        COUNTA(1, ANY) "COUNTA(value 1, [value 2, …])" "How many are not empty";
        ABS(1, 1) "ABS(number)" "The absolute value";
        ROUND(1, 2) "ROUND(number, [places])" "Rounded to a number of decimal places";
        ROUNDUP(1, 2) "ROUNDUP(number, [places])" "Rounded away from 0";
        ROUNDDOWN(1, 2) "ROUNDDOWN(number, [places])" "Rounded towards 0";
        TRUNC(1, 2) "TRUNC(number, [places])" "Cut to a number of decimal places";
        INT(1, 1) "INT(number)" "Rounded down to a whole number";
        CEILING(1, 2) "CEILING(number, [multiple])" "Up to the next multiple";
        FLOOR(1, 2) "FLOOR(number, [multiple])" "Down to the multiple below";
        MOD(2, 2) "MOD(dividend, divisor)" "The remainder, with the divisor's sign";
        QUOTIENT(2, 2) "QUOTIENT(dividend, divisor)" "The whole part of a division";
        POWER(2, 2) "POWER(base, exponent)" "A number to a power";
        SQRT(1, 1) "SQRT(number)" "The square root";
        EXP(1, 1) "EXP(number)" "e to a power";
        LN(1, 1) "LN(number)" "The natural logarithm";
        LOG(1, 2) "LOG(number, [base])" "The logarithm, base 10 unless given";
        LOG10(1, 1) "LOG10(number)" "The logarithm in base 10";
        SIGN(1, 1) "SIGN(number)" "1 for a positive number, -1 for a negative one, 0 for zero";
        VALUE(1, 1) "VALUE(text)" "Text as a number";
        RAND(0, 0) "RAND()" "A random number between 0 and 1";
        RANDBETWEEN(2, 2) "RANDBETWEEN(smallest, largest)" "A random whole number between two numbers";
        PI(0, 0) "PI()" "The number pi";
    }
    "Text" {
        CONCATENATE(1, ANY) "CONCATENATE(text 1, [text 2, …])" "Texts joined together";
        CONCAT(1, ANY) "CONCAT(text 1, [text 2, …])" "Texts joined together";
        LEN(1, 1) "LEN(text)" "How many characters a text has";
        LEFT(1, 2) "LEFT(text, [characters])" "Characters from the start";
        RIGHT(1, 2) "RIGHT(text, [characters])" "Characters from the end";
        MID(3, 3) "MID(text, start, characters)" "Characters from a position (the first is 1)";
        UPPER(1, 1) "UPPER(text)" "In capitals";
        LOWER(1, 1) "LOWER(text)" "In small letters";
        TRIM(1, 1) "TRIM(text)" "Without spaces at the ends or doubled ones";
        SUBSTITUTE(3, 4) "SUBSTITUTE(text, old, new, [which one])" "Old text replaced with new, everywhere or one occurrence only";
        REPLACE(4, 4) "REPLACE(text, start, characters, new)" "Characters at a position replaced with new text";
        FIND(2, 3) "FIND(what, text, [start])" "Where one text is in another, 0 when it is not";
        SEARCH(2, 3) "SEARCH(what, text, [start])" "Like FIND, whatever the case";
        CONTAINS(2, 2) "CONTAINS(text, what)" "Whether a text has another in it";
        EXACT(2, 2) "EXACT(text 1, text 2)" "Whether two texts are the same, case included";
        REPT(2, 2) "REPT(text, times)" "A text repeated";
        TEXT(2, 2) "TEXT(value, format)" "A number or date as text by a format, such as \"0.00\", \"#,##0\", \"0%\" or \"YYYY-MM-DD HH:mm\"";
        T(1, 1) "T(value)" "The value when it is text, else empty text";
        ENCODEURL(1, 1) "ENCODEURL(text)" "Text written so it can go in a web address";
        SPLIT(2, 2) "SPLIT(text, separator)" "Text cut into several values at a separator";
        JOIN(2, ANY) "JOIN(separator, value 1, [value 2, …])" "Values joined with a separator, empty ones left out";
        TEXTJOIN(2, ANY) "TEXTJOIN(separator, value 1, [value 2, …])" "Values joined with a separator, empty ones left out";
        REGEXMATCH(2, 2) "REGEXMATCH(text, regular expression)" "Whether a text matches a regular expression";
        REGEXREPLACE(3, 3) "REGEXREPLACE(text, regular expression, new)" "What matches a regular expression replaced";
        REGEXEXTRACT(2, 2) "REGEXEXTRACT(text, regular expression)" "The first match of a regular expression";
    }
    "Dates" {
        TODAY(0, 0) "TODAY()" "Today's date";
        NOW(0, 0) "NOW()" "The date and time now";
        DATE(3, 5) "DATE(year, month, day, [hour], [minute])" "A date from its parts";
        YEAR(1, 1) "YEAR(date)" "The year of a date";
        MONTH(1, 1) "MONTH(date)" "The month of a date";
        DAY(1, 1) "DAY(date)" "The day of the month";
        HOUR(1, 1) "HOUR(date)" "The hour";
        MINUTE(1, 1) "MINUTE(date)" "The minute";
        SECOND(1, 1) "SECOND(date)" "The second";
        QUARTER(1, 1) "QUARTER(date)" "The quarter a date is in";
        WEEKDAY(1, 2) "WEEKDAY(date, [kind])" "The day of the week: kind 1 counts from Sunday (the default), kind 2 from Monday";
        WEEKNUM(1, 2) "WEEKNUM(date, [kind])" "The week of the year: weeks start on Sunday in kind 1 (the default), on Monday in kind 2";
        DATEDIF(3, 3) "DATEDIF(start, end, unit)" "The time between two dates, in \"Y\", \"M\", \"D\", \"YM\", \"MD\" or \"YD\"";
        DAYS(2, 2) "DAYS(end, start)" "How many days apart two dates are";
        DATEADD(3, 3) "DATEADD(date, amount, unit)" "A date with time added, in \"days\", \"weeks\", \"months\", \"years\", \"hours\" or \"minutes\"";
        EDATE(2, 2) "EDATE(date, months)" "The same day some months later (earlier when negative)";
        EOMONTH(2, 2) "EOMONTH(date, months)" "The last day of the month some months later";
        WORKDAY(2, 3) "WORKDAY(start, days, [holidays])" "The date some working days later, without weekends and holidays";
        NETWORKDAYS(2, 3) "NETWORKDAYS(start, end, [holidays])" "The working days between two dates, both included";
        DATEVALUE(1, 1) "DATEVALUE(text)" "Text as a date";
        TIMESTR(1, 1) "TIMESTR(date)" "The time of a date, such as 09:30:00";
        DATESTR(1, 1) "DATESTR(date)" "The day of a date, such as 2026-01-30";
        ISTODAY(1, 1) "ISTODAY(date)" "Whether a date is today";
    }
    "Other" {
        RECORD_ID(0, 0) "RECORD_ID()" "This record's id";
        CREATED_TIME(0, 0) "CREATED_TIME()" "When this record was made";
        LAST_MODIFIED_TIME(0, 0) "LAST_MODIFIED_TIME()" "When this record last changed";
        ARRAYJOIN(1, 2) "ARRAYJOIN(values, [separator])" "Several values joined into text with a separator";
        ARRAYUNIQUE(1, ANY) "ARRAYUNIQUE(values)" "The values without repeats";
        COUNTIF(2, 2) "COUNTIF(values, condition)" "How many values meet a condition: a value, or a comparison such as \">5\"";
        FIRST(1, ANY) "FIRST(values)" "The first that is not empty";
        LAST(1, ANY) "LAST(values)" "The last that is not empty";
    }
}

pub(super) fn docs() -> &'static [FnDoc] { DOCS }

/// The function called `name` (any case), with its fewest and most arguments.
pub(super) fn lookup(name: &str) -> Option<(F, usize, usize)> {
    let i = DOCS.iter().position(|d| d.name.eq_ignore_ascii_case(name))?;
    let (f, min, max) = ARITY[i];
    Some((f, min as usize, if max == ANY { usize::MAX } else { max as usize }))
}

/// Why `n` arguments are wrong for `name`, if they are.
pub(super) fn arity_error(name: &str, f: F, min: usize, max: usize, n: usize) -> Option<String> {
    let name = name.to_ascii_uppercase();
    if n < min || n > max {
        return Some(match (min, max) {
            (0, 0) => format!("{name} takes no arguments"),
            _ if min == max => format!("{name} needs {min} arguments exactly"),
            _ if n < min => format!("{name} needs {min} arguments at least"),
            _ => format!("{name} takes {max} arguments at most"),
        });
    }
    (f == F::IFS && n % 2 == 1).then(|| "The arguments of IFS go in pairs (condition, value)".to_string())
}
