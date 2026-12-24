//! What brushes, blends, effects and undo steps are called.

use crate::settings::tr;
use moon_draw::blend::Blend;
use moon_draw::brush::{Brush, Grain, Tip};
use moon_draw::three::props::Prop;
use moon_draw::three::ready::{Hand, Ready};
use moon_draw::three::rig::Role;

/// What a model's maker forbids.
pub fn term(t: moon_draw::three::terms::Term) -> &'static str {
    use moon_draw::three::terms::Term::*;
    tr(match t {
        Credit => "using it unnamed", PassOn => "passing the model on", Sell => "commercial use", Adult => "adult content", Politics => "politics and religion",
        Violence => "gore and violence", Parts => "taking parts of it for other models", Games => "game mods", Insult => "insulting people or the character", Claim => "calling it your own work",
    })
}

pub fn brush(b: &Brush) -> String {
    if !b.name.is_empty() { return b.name.clone() }
    match b.id.as_str() {
        "pencil" => tr("Pencil"), "mech-pencil" => tr("Mechanical pencil"), "soft-pencil" => tr("Soft pencil"), "hard-pencil" => tr("Hard pencil"), "blue-pencil" => tr("Blue sketching pencil"), "shader-pencil" => tr("Shading pencil"), "colour-pencil" => tr("Coloured pencil"),
        "charcoal" => tr("Charcoal"), "willow" => tr("Willow charcoal"), "conte" => tr("Conté"), "crayon" => tr("Crayon"), "pastel" => tr("Pastel"), "oil-pastel" => tr("Oil pastel"), "chalk" => tr("Chalk"),
        "g-pen" => tr("G-pen"), "tech-pen" => tr("Technical pen"), "brush-pen" => tr("Brush pen"), "studio-pen" => tr("Studio pen"), "fine-liner" => tr("Fineliner"), "gel-pen" => tr("Gel pen"), "ballpoint" => tr("Ballpoint pen"), "syrup" => tr("Syrup"), "dry-ink" => tr("Dry ink"), "rough-ink" => tr("Rough ink"), "ink-bleed" => tr("Bleeding ink"),
        "calligraphy" => tr("Calligraphy"), "monoline" => tr("Monoline"), "script" => tr("Script"), "broad-nib" => tr("Broad nib"), "blackletter" => tr("Blackletter"), "chalk-letter" => tr("Chalkboard"), "wet-letter" => tr("Wet lettering"),
        "marker" => tr("Marker"), "copic" => tr("Alcohol marker"), "highlighter" => tr("Highlighter"), "felt-tip" => tr("Felt tip"), "dry-marker" => tr("Dry marker"), "chisel" => tr("Chisel marker"),
        "watercolor" => tr("Watercolour"), "wet" => tr("Wet brush"), "wash" => tr("Wash"), "water-detail" => tr("Watercolour detail"), "granulated" => tr("Granulating colour"), "water-bloom" => tr("Water bloom"), "water-drops" => tr("Water drops"),
        "oil" => tr("Oil"), "gouache" => tr("Gouache"), "round-brush" => tr("Round brush"), "flat-brush" => tr("Flat brush"), "acrylic" => tr("Acrylic"), "dry-brush" => tr("Dry brush"), "impasto" => tr("Impasto"), "palette-knife" => tr("Palette knife"), "old-master" => tr("Old master"), "fresco" => tr("Fresco"),
        "airbrush" => tr("Airbrush"), "soft-brush" => tr("Soft brush"), "medium-air" => tr("Medium airbrush"), "hard-air" => tr("Hard airbrush"), "grain-air" => tr("Grainy airbrush"),
        "spray" => tr("Spray"), "fine-spray" => tr("Fine spray"), "fat-cap" => tr("Fat cap"), "splatter" => tr("Splatter"), "drips" => tr("Drips"),
        "concrete" => tr("Concrete"), "wood" => tr("Wood"), "linen" => tr("Linen"), "sponge" => tr("Sponge"), "grit" => tr("Grit"), "fur" => tr("Fur"), "hair" => tr("Hair"),
        "screentone" => tr("Screentone brush"), "tone-lines" => tr("Tone of lines"), "tone-soft" => tr("Soft tone"), "hatching" => tr("Hatching"), "cross-hatch" => tr("Cross-hatching"), "speed-line" => tr("Speed line"), "pixel" => tr("Pixel"),
        "clouds" => tr("Clouds"), "smoke" => tr("Smoke"), "leaves" => tr("Leaves"), "foliage" => tr("Foliage"), "grass" => tr("Grass"), "snow" => tr("Snow"), "rain" => tr("Rain"), "bubbles" => tr("Bubbles"),
        "glow-pen" => tr("Light pen"), "light-soft" => tr("Soft light brush"), "neon" => tr("Neon"), "sparks" => tr("Sparks"), "stars" => tr("Stars"), "hearts" => tr("Hearts"), "bokeh" => tr("Bokeh"),
        "smudge" => tr("Smudge"), "soften" => tr("Soften"), "bristle-smudge" => tr("Bristle smudge"), "blur" => tr("Blur"),
        "push" => tr("Push"), "swell" => tr("Swell"), "pinch" => tr("Pinch"), "twirl" => tr("Twirl"),
        "eraser" => tr("Eraser"), "soft-eraser" => tr("Soft eraser"), "kneaded" => tr("Kneaded eraser"),
        other => return other.to_string(),
    }.to_string()
}
pub fn brush_group(g: &str) -> &'static str {
    match g { "sketch" => tr("Sketching"), "charcoal" => tr("Charcoal and chalk"), "ink" => tr("Inking"), "letter" => tr("Lettering"), "marker" => tr("Markers"), "water" => tr("Watercolours"), "paint" => tr("Painting"), "air" => tr("Airbrushes"),
        "spray" => tr("Spray paint"), "texture" => tr("Textures"), "comic" => tr("Comics"), "nature" => tr("Nature"), "light" => tr("Light@@brushes"), "blend" => tr("Blending"), "liquify" => tr("Liquify"), "erasers" => tr("Erasers"), _ => tr("My brushes") }
}
pub fn tip(t: Tip) -> &'static str {
    match t { Tip::Round => tr("Round"), Tip::Flat => tr("Flat@@tip"), Tip::Bristle => tr("Bristles"), Tip::Pixel => tr("Pixel"), Tip::Blob => tr("Uneven"), Tip::Cloud => tr("Puff"), Tip::Leaf => tr("Leaf"), Tip::Star => tr("Star"), Tip::Ring => tr("Bubble"), Tip::Snow => tr("Snowflake"), Tip::Grass => tr("Blade of grass"), Tip::Heart => tr("Heart"), Tip::Hatch => tr("Hatching"), Tip::Picture => tr("Picture@@tip") }
}
pub fn grain(g: Grain) -> &'static str {
    match g { Grain::None => tr("Smooth@@grain"), Grain::Paper => tr("Paper"), Grain::Canvas => tr("Canvas@@grain"), Grain::Rough => tr("Rough"), Grain::Dots => tr("Dots"), Grain::Lines => tr("Lines"), Grain::Speckle => tr("Specks"), Grain::Wood => tr("Wood") }
}
pub fn blend(b: Blend) -> &'static str {
    match b {
        Blend::Through => tr("Pass through"), Blend::Normal => tr("Normal"), Blend::Darken => tr("Darken"), Blend::Multiply => tr("Multiply"), Blend::ColorBurn => tr("Colour burn"), Blend::LinearBurn => tr("Linear burn"),
        Blend::Lighten => tr("Lighten"), Blend::Screen => tr("Screen"), Blend::ColorDodge => tr("Colour dodge"), Blend::Add => tr("Add (glow)"), Blend::Overlay => tr("Overlay"), Blend::SoftLight => tr("Soft light"),
        Blend::HardLight => tr("Hard light"), Blend::VividLight => tr("Vivid light"), Blend::Difference => tr("Difference"), Blend::Exclusion => tr("Exclusion"), Blend::Subtract => tr("Subtract"), Blend::Divide => tr("Divide"),
        Blend::Hue => tr("Hue"), Blend::Saturation => tr("Saturation"), Blend::Color => tr("Colour"), Blend::Luminosity => tr("Luminosity"),
    }
}
pub fn effect(name: &str) -> &'static str {
    match name {
        "outline" => tr("Outline"), "shadow" => tr("Drop shadow"), "inner-shadow" => tr("Inner shadow"), "glow" => tr("Glow"), "inner-glow" => tr("Inner glow"), "bevel" => tr("Bevel"),
        "layer-color" => tr("Layer colour"), "overlay" => tr("Colour overlay"), "gradient-overlay" => tr("Gradient overlay"), "blur" => tr("Gaussian blur"), "motion-blur" => tr("Motion blur"), "tone" => tr("Screentone"),
        "water-edge" => tr("Watercolour edge"), "paper" => tr("Paper texture"), "lines" => tr("Extract lines"), "adjust" => tr("Colour adjustment"), "posterize" => tr("Posterize"), "invert" => tr("Invert"),
        "threshold" => tr("Threshold"), "pixelate" => tr("Pixelate"), "shift" => tr("Colour shift"), "noise" => tr("Noise"),
        "color-tone" => tr("Colour halftone"), "neon" => tr("Neon light"), "long-shadow" => tr("Long shadow"), "emboss" => tr("Relief"), "bloom" => tr("Bloom"), "sharpen" => tr("Sharpen"), "glitch" => tr("Glitch"), "scanlines" => tr("Scan lines"), "oil-paint" => tr("Oil painting"),
        "crystal" => tr("Crystals"), "vignette" => tr("Vignette"), "dither" => tr("Dithering"), "balance" => tr("Colour balance"), "curves" => tr("Curves"), "gradient-map" => tr("Gradient map"), "ripple" => tr("Ripples"), "rainbow" => tr("Rainbow"), _ => tr("Effect"),
    }
}
/// What undo would take back.
pub fn step(what: &str) -> &'static str {
    match what {
        "stroke" => tr("Stroke@@draw"), "shape" => tr("Shape"), "fill" | "bucket" => tr("Fill"), "clear" => tr("Clear"), "select" => tr("Selection"), "move" => tr("Move"),
        "add-layer" => tr("New layer"), "remove-layer" => tr("Delete layer"), "duplicate-layer" => tr("Duplicate layer"), "move-layer" => tr("Move layer"), "group" | "ungroup" => tr("Layer group"),
        "rasterize" => tr("Turn into pixels"), "merge" => tr("Merge layers"), "mask" => tr("Mask"), "crop" | "resize" | "turn" | "mirror" => tr("Canvas"), "pose" => tr("Pose"), "camera" => tr("Camera"), "effect" => tr("Effect"),
        _ => tr("Layer settings"),
    }
}

// ---------------------------------------------------------------- figures

pub fn ready(r: Ready) -> &'static str {
    match r {
        Ready::Stand => tr("Standing"), Ready::Weight => tr("At ease"), Ready::Hips => tr("Hands on hips"), Ready::Crossed => tr("Arms crossed"), Ready::Think => tr("Thinking"), Ready::Wave => tr("Waving"),
        Ready::Point => tr("Pointing"), Ready::Cheer => tr("Cheering"), Ready::Walk => tr("Walking"), Ready::Run => tr("Running"), Ready::Jump => tr("Jumping"), Ready::Sit => tr("Sitting"),
        Ready::SitFloor => tr("On the floor"), Ready::Lotus => tr("Cross-legged"), Ready::Kneel => tr("Kneeling"), Ready::OneKnee => tr("On one knee"), Ready::Crouch => tr("Crouching"), Ready::Lie => tr("Lying"),
        Ready::Guard => tr("On guard"), Ready::Punch => tr("Punch"), Ready::Kick => tr("Kick"), Ready::Sword => tr("With a sword"), Ready::Dance => tr("Dancing"), Ready::Fly => tr("Flying"),
        Ready::Back => tr("Looking back"), Ready::TPose => tr("T-pose"), Ready::APose => tr("A-pose"),
    }
}
pub fn hand(h: Hand) -> &'static str {
    match h { Hand::Relaxed => tr("Relaxed@@hand"), Hand::Open => tr("Open@@hand"), Hand::Fist => tr("Fist"), Hand::Point => tr("Pointing@@hand"), Hand::Peace => tr("Peace"), Hand::ThumbUp => tr("Thumb up"), Hand::Ok => tr("OK@@hand"), Hand::Grip => tr("Holding"), Hand::Claw => tr("Claw") }
}
pub fn prop(p: Prop) -> &'static str {
    match p { Prop::Box => tr("Box"), Prop::Ball => tr("Ball"), Prop::Cylinder => tr("Cylinder"), Prop::Cone => tr("Cone"), Prop::Panel => tr("Panel"), Prop::Stairs => tr("Stairs"), Prop::Chair => tr("Chair"), Prop::Stool => tr("Stool"), Prop::Table => tr("Table@@thing"), Prop::Sword => tr("Sword"), Prop::Staff => tr("Staff"), Prop::Phone => tr("Phone") }
}
/// A part of a body: "Left hand".
pub fn part(r: Role) -> String {
    let name = match r.left() {
        Role::HIPS => tr("Hips"), Role::SPINE => tr("Waist"), Role::CHEST | Role::UPPER_CHEST => tr("Chest"), Role::NECK => tr("Neck"), Role::HEAD => tr("Head"),
        Role::SHOULDER => tr("shoulder"), Role::UPPER_ARM => tr("upper arm"), Role::LOWER_ARM => tr("forearm"), Role::HAND => tr("hand"), Role::UPPER_LEG => tr("thigh"), Role::LOWER_LEG => tr("lower leg"), Role::FOOT => tr("foot"), Role::TOES => tr("toes"),
        _ => match r.as_finger().map_or(0, |f| f.0) { 0 => tr("thumb"), 1 => tr("index finger"), 2 => tr("middle finger"), 3 => tr("ring finger"), _ => tr("little finger") },
    };
    if r == r.other() { return name.into() }
    format!("{} {name}", if r.is_right() { tr("Right") } else { tr("Left") })
}
/// An expression as its maker called it, or what that means: mostly the names models for MikuMikuDance
/// share, with a side and a number after them (`にこり２右`: Cheerful (right) 2).
pub fn feel(name: &str) -> String {
    let whole: String = name.trim().chars().map(|c| match c { '０'..='９' => char::from(b'0' + (c as u32 - '０' as u32) as u8), '＋' => '+', c => c }).collect();
    if let Some(t) = feeling(&whole) { return t.into() }
    let (mut n, mut side, mut more) = (whole.clone(), None, String::new());
    for _ in 0..2 {
        let cut = n.trim_end_matches(|c: char| c.is_ascii_digit() || c == '+').len();
        if cut > 0 { more.insert_str(0, &n[cut..]); n.truncate(cut); }
        if side.is_some() { break }
        let end = |a: &str| n.strip_suffix(a).filter(|r| a.starts_with('_') || r.ends_with(|c: char| !c.is_ascii())).map(str::to_string);
        if let Some(r) = end("_R").or_else(|| end("_r")).or_else(|| end("R")) { (n, side) = (r, Some(true)); }
        else if let Some(r) = end("_L").or_else(|| end("_l")).or_else(|| end("L")) { (n, side) = (r, Some(false)); }
        else if let Some(i) = n.find(['右', '左']).filter(|_| n.chars().count() > 1) { side = Some(n[i..].starts_with('右')); n.remove(i); }
    }
    // (`まばたきA`: another of the same)
    if let Some(c @ ('A' | 'B')) = n.chars().last().filter(|_| !n.is_ascii()) { n.pop(); more = format!("{c}{more}"); }
    let Some(t) = feeling(&n) else { return whole };
    let t = match side { Some(true) => crate::localized_format!("{} (right)", t), Some(false) => crate::localized_format!("{} (left)", t), None => t.to_string() };
    if more.is_empty() { t } else { format!("{t} {more}") }
}
fn feeling(n: &str) -> Option<&'static str> {
    Some(match n.to_lowercase().as_str() {
        "まばたき" | "blink" | "眨眼" => tr("Eyes shut"), "笑い" | "笑い目" | "ウィンク笑" => tr("Smiling eyes"), "ウィンク" | "blink_l" | "blinkleft" => tr("Wink left"), "ウィンク右" | "blink_r" | "blinkright" => tr("Wink right"), "ウィンク２" | "ウィンク2" => tr("Smiling wink left"), "ウィンク２右" | "ｳｨﾝｸ２右" | "ｳｨﾝｸ2右" | "ウィンク2右" => tr("Smiling wink right"),
        "びっくり" | "surprised" => tr("Surprised"), "じと目" | "jito" => tr("Half-shut eyes"), "ｷﾘｯ" | "キリッ" | "きりっ" => tr("Sharp eyes"), "なごみ" => tr("At peace"), "はぅ" => tr("Squeezed shut"), "瞳小" => tr("Small pupils"), "瞳大" => tr("Large pupils"), "悲しむ" | "悲しい" | "哀しい" | "sad" | "sorrow" => tr("Sad"),
        "真面目" => tr("Serious"), "困る" => tr("Troubled"), "怒り" | "angry" => tr("Angry"), "にこり" => tr("Cheerful"), "上" => tr("Up"), "下" => tr("Down"),
        "あ" | "aa" | "a" => tr("Mouth: a"), "い" | "ih" | "i" => tr("Mouth: i"), "う" | "ou" | "u" => tr("Mouth: u"), "え" | "ee" | "e" => tr("Mouth: e"), "お" | "oh" | "o" => tr("Mouth: o"), "ん" => tr("Mouth: closed"), "あ２" | "あ2" => tr("Mouth: a, wide"), "ワ" => tr("Open smile"),
        "にやり" => tr("Smirk"), "にやり２" | "にやり2" => tr("Smirk 2"), "にっこり" | "happy" | "joy" | "fun" => tr("Smile"), "ぺろっ" => tr("Tongue out"), "てへぺろ" => tr("Cheeky"), "口角上げ" => tr("Mouth corners up"), "口角下げ" => tr("Mouth corners down"), "口横広げ" => tr("Mouth wider"), "むっ" => tr("Pout"), "∧" => tr("Mouth ∧"), "□" => tr("Square mouth"),
        "照れ" | "頬染め" => tr("Blush"), "涙" | "泪" => tr("Tears"), "青ざめる" => tr("Gone pale"), "relaxed" => tr("Relaxed face"),
        "たれ目" | "垂れ目" => tr("Drooping eyes"),
        "悲しい目" => tr("Sad eyes"),
        "恐ろしい子！" | "恐ろしい子" => tr("Shocked, eyes blank"),
        "はちゅ目" | "はちゅ" => tr("Round blank eyes"),
        "星目" => tr("Star eyes"),
        "はぁと" | "はぁと目" | "ハート" => tr("Heart eyes"),
        "カメラ目" => tr("Eyes to the viewer"),
        "ハイライト消" | "ハイライト消し" => tr("No shine in the eyes"),
        "見開く" => tr("Eyes wide open"),
        "in" => tr("Looking in"),
        "out" => tr("Looking out"),
        "lookup" | "up" => tr("Looking up"),
        "lookdown" | "down" => tr("Looking down"),
        "lookleft" | "left" => tr("Looking left"),
        "lookright" | "right" => tr("Looking right"),
        "入" => tr("Drawn together"),
        "前" => tr("Forward"),
        "中" => tr("Middle@@place"),
        "平行" => tr("Level"),
        "怪訝" => tr("Puzzled"),
        "口" => tr("Mouth aside"),
        "口斜" => tr("Slanted mouth"),
        "口上" => tr("Mouth higher"),
        "口下" => tr("Mouth lower"),
        "口後" => tr("Mouth further back"),
        "口横狭げ" | "口横狭め" | "口横縮小" => tr("Mouth narrower"),
        "口角前" => tr("Mouth corners forward"),
        "唇中" => tr("Lips inward"),
        "歯上げ" => tr("Teeth up"),
        "歯下げ" => tr("Teeth down"),
        "舌下" => tr("Tongue down"),
        "頬を膨" | "頬膨らみ" => tr("Puffed cheeks"),
        "鼻上" => tr("Nose higher"),
        "鼻下" => tr("Nose lower"),
        "齶" => tr("Jaw aside"),
        "齶上" => tr("Jaw up"),
        "齶前" => tr("Jaw forward"),
        "なんで" => tr("Wavering mouth"),
        "ああ" => tr("Mouth: a, very wide"),
        "いい" => tr("Mouth: i, wide"),
        "д" => tr("Shouting mouth"),
        "汗" => tr("Sweat"),
        "惊" => tr("Startled"),
        "透過" => tr("See-through"),
        "髪高光消" => tr("No shine in the hair"),
        "facered" => tr("Blush"),
        "zzz" => tr("Asleep"),
        _ => return None,
    })
}
/// Why a model can't be read, for the reasons one meets.
pub fn model_error(e: &str) -> String {
    match e {
        "the zip has a password: take the files out of it first" => tr("The zip has a password: take the files out of it first").into(), "there is no 3D model in the zip" => tr("There is no 3D model in the zip").into(), "the file is too large" => tr("The file is too large").into(),
        e => e.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;
    #[test]
    fn expressions_are_told_with_their_side_and_number() {
        for (a, b) in [("笑い目+右", "Smiling eyes (right) +"), ("にこり２右", "Cheerful (right) 2"), ("口横広げ2左", "Mouth wider (left) 2"), ("じと目L", "Half-shut eyes (left)"), ("右口角上げ", "Mouth corners up (right)"),
            ("Up_L", "Looking up (left)"), ("д左2", "Shouting mouth (left) 2"), ("困るA", "Troubled A"), ("ハイライト消し", "No shine in the eyes"), ("ウィンク２右", "Smiling wink right"), ("ｳｨﾝｸ２右", "Smiling wink right"), ("O(∩_∩)O", "O(∩_∩)O"), ("lip thin2", "lip thin2")] {
            assert_eq!(super::feel(a), b);
        }
    }
}
