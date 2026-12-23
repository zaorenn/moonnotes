//! What brushes, blends, effects and undo steps are called.

use crate::settings::tr;
use moon_draw::blend::Blend;
use moon_draw::brush::Brush;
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
        "g-pen" => tr("G-pen"), "tech-pen" => tr("Technical pen"), "brush-pen" => tr("Brush pen"), "calligraphy" => tr("Calligraphy"), "dry-ink" => tr("Dry ink"), "pixel" => tr("Pixel"),
        "pencil" => tr("Pencil"), "mech-pencil" => tr("Mechanical pencil"), "soft-pencil" => tr("Soft pencil"), "charcoal" => tr("Charcoal"), "crayon" => tr("Crayon"), "pastel" => tr("Pastel"),
        "marker" => tr("Marker"), "watercolor" => tr("Watercolour"), "wet" => tr("Wet brush"), "oil" => tr("Oil"), "gouache" => tr("Gouache"), "airbrush" => tr("Airbrush"),
        "spray" => tr("Spray"), "sparks" => tr("Sparks"), "smudge" => tr("Smudge"), "soften" => tr("Soften"), "blur" => tr("Blur"),
        "eraser" => tr("Eraser"), "soft-eraser" => tr("Soft eraser"), "kneaded" => tr("Kneaded eraser"),
        other => return other.to_string(),
    }.to_string()
}
pub fn brush_group(g: &str) -> &'static str {
    match g { "pens" => tr("Pens"), "pencils" => tr("Pencils"), "paint" => tr("Paint"), "effects" => tr("Effects@@brushes"), "blend" => tr("Blending"), "erasers" => tr("Erasers"), _ => tr("My brushes") }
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
        "threshold" => tr("Threshold"), "pixelate" => tr("Pixelate"), "shift" => tr("Colour shift"), "noise" => tr("Noise"), _ => tr("Effect"),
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
/// An expression as its maker called it, or what that means.
pub fn feel(name: &str) -> String {
    let n = name.trim();
    match n.to_lowercase().as_str() {
        "まばたき" | "blink" | "眨眼" => tr("Eyes shut"), "笑い" | "ウィンク笑" => tr("Smiling eyes"), "ウィンク" | "blink_l" | "blinkleft" => tr("Wink left"), "ウィンク右" | "blink_r" | "blinkright" => tr("Wink right"), "ウィンク２" | "ウィンク2" => tr("Smiling wink left"), "ウィンク２右" | "ｳｨﾝｸ２右" | "ウィンク2右" => tr("Smiling wink right"),
        "びっくり" | "surprised" => tr("Surprised"), "じと目" | "jito" => tr("Half-shut eyes"), "ｷﾘｯ" | "キリッ" | "きりっ" => tr("Sharp eyes"), "なごみ" => tr("At peace"), "はぅ" => tr("Squeezed shut"), "瞳小" => tr("Small pupils"), "瞳大" => tr("Large pupils"), "悲しむ" | "悲しい" | "哀しい" | "sad" | "sorrow" => tr("Sad"),
        "真面目" => tr("Serious"), "困る" => tr("Troubled"), "怒り" | "angry" => tr("Angry"), "にこり" => tr("Cheerful"), "上" => tr("Up"), "下" => tr("Down"),
        "あ" | "aa" | "a" => tr("Mouth: a"), "い" | "ih" | "i" => tr("Mouth: i"), "う" | "ou" | "u" => tr("Mouth: u"), "え" | "ee" | "e" => tr("Mouth: e"), "お" | "oh" | "o" => tr("Mouth: o"), "ん" => tr("Mouth: closed"), "あ２" | "あ2" => tr("Mouth: a, wide"), "ワ" => tr("Open smile"),
        "にやり" => tr("Smirk"), "にやり２" | "にやり2" => tr("Smirk 2"), "にっこり" | "happy" | "joy" | "fun" => tr("Smile"), "ぺろっ" => tr("Tongue out"), "てへぺろ" => tr("Cheeky"), "口角上げ" => tr("Mouth corners up"), "口角下げ" => tr("Mouth corners down"), "口横広げ" => tr("Mouth wider"), "むっ" => tr("Pout"), "∧" => tr("Mouth ∧"), "□" => tr("Square mouth"),
        "照れ" | "頬染め" => tr("Blush"), "涙" | "泪" => tr("Tears"), "青ざめる" => tr("Gone pale"), "relaxed" => tr("Relaxed face"),
        _ => return n.to_string(),
    }.into()
}
/// Why a model can't be read, for the reasons one meets.
pub fn model_error(e: &str) -> String {
    match e {
        "the zip has a password: take the files out of it first" => tr("The zip has a password: take the files out of it first").into(), "there is no 3D model in the zip" => tr("There is no 3D model in the zip").into(), "the file is too large" => tr("The file is too large").into(),
        e => e.to_string(),
    }
}
