//! What a maker's note seems to ask, in a few words: such notes are mostly in Chinese or Japanese, and
//! whoever can't read them should still learn that a model may not be sold or passed on. Known words
//! only, looked for where the note forbids things; the note itself is what counts.

/// Something a note forbids, or asks for ([`Term::Credit`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Term { Credit, PassOn, Sell, Adult, Politics, Violence, Parts, Games, Insult, Claim }

const WORDS: [(Term, &[&str]); 9] = [
    (Term::PassOn, &["二次配布", "二次发布", "二次發布", "再配布", "转载", "redistribut"]),
    (Term::Sell, &["商业", "商業", "商用", "営利", "commercial"]),
    (Term::Adult, &["r18", "r-18", "色情", "成人", "エロ", "porn", "sexual"]),
    (Term::Politics, &["政治", "宗教", "politic", "religio"]),
    (Term::Violence, &["血腥", "暴力", "グロ", "violence", "gore"]),
    (Term::Parts, &["拆取", "拆分", "部件", "一部を", "移植", "其他角色", "take parts"]),
    (Term::Games, &["游戏mod", "遊戲mod", "ゲームmod", "game mod"]),
    (Term::Insult, &["侮辱", "侮蔑", "誹謗", "contempt", "insult"]),
    (Term::Claim, &["原作者", "製作者を騙", "自作発言", "original creator", "claim"]),
];
const NO: [&str; 9] = ["禁止", "不允许", "不允許", "不可", "禁ず", "forbid", "prohibit", "not allowed", "don't"];
const CREDIT: [&str; 6] = ["注明", "註明", "借物", "クレジット", "credit", "署名"];

/// What the note forbids and asks for, each once.
pub fn terms(note: &str) -> Vec<Term> {
    let (mut out, mut under) = (vec![], false);
    let mut add = |t: Term| if !out.contains(&t) { out.push(t) };
    for l in note.lines() {
        let l = l.trim().to_lowercase();
        let has = |w: &[&str]| w.iter().any(|w| l.contains(w));
        // (a heading: `——禁止事项——`, `---Edit and Redistribution---`, `【…】`)
        let head = ["—", "-", "=", "【", "■■", "*", "#", "["].iter().any(|m| l.starts_with(m)) && l.chars().filter(|c| c.is_alphanumeric()).count() < 40;
        let no = has(&NO);
        if head { under = no; }
        if has(&CREDIT) && !no { add(Term::Credit); }
        if (under || no) && !head { for (t, w) in WORDS { if has(w) { add(t); } } }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_note_in_short() {
        let t = terms("感谢喜欢\n请在借物表中注明：\n\n——————允许事项——————\n改造，但不允许拆取部件/贴图\n——————禁止事项——————\n对于模型的二次配布（无论是否改造）\n用于制作非法、政治、宗教、血腥暴力、R18内容\n商业使用（涉及金钱交易的使用）\n\n——————免责条款——————\n原作者不承担");
        assert_eq!(t, [Term::Credit, Term::Parts, Term::PassOn, Term::Adult, Term::Politics, Term::Violence, Term::Sell]);
        assert_eq!(terms("--- Forbidden ---\n■ Redistribution\n■ Commercial use\n--- Allowed ---\nCommercial work after asking"), [Term::PassOn, Term::Sell]);
        assert!(terms("A chair. Do what you like with it.").is_empty());
    }
}
