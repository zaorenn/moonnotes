//! What brushes, blends, effects and undo steps are called.

use crate::settings::tr;
use moon_draw::blend::Blend;
use moon_draw::brush::Brush;
use moon_draw::three::props::Prop;
use moon_draw::three::ready::{Hand, Ready};
use moon_draw::three::rig::Role;

pub fn brush(b: &Brush) -> String {
    if !b.name.is_empty() { return b.name.clone() }
    match b.id.as_str() {
        "g-pen" => tr("蘸水笔", "G-pen"), "tech-pen" => tr("针管笔", "Technical pen"), "brush-pen" => tr("毛笔", "Brush pen"), "calligraphy" => tr("书法笔", "Calligraphy"), "dry-ink" => tr("干墨", "Dry ink"), "pixel" => tr("像素", "Pixel"),
        "pencil" => tr("铅笔", "Pencil"), "mech-pencil" => tr("自动铅笔", "Mechanical pencil"), "soft-pencil" => tr("软铅笔", "Soft pencil"), "charcoal" => tr("炭笔", "Charcoal"), "crayon" => tr("蜡笔", "Crayon"), "pastel" => tr("粉彩", "Pastel"),
        "marker" => tr("马克笔", "Marker"), "watercolor" => tr("水彩", "Watercolour"), "wet" => tr("湿画笔", "Wet brush"), "oil" => tr("油画", "Oil"), "gouache" => tr("水粉", "Gouache"), "airbrush" => tr("喷枪", "Airbrush"),
        "spray" => tr("喷漆", "Spray"), "sparks" => tr("火花", "Sparks"), "smudge" => tr("涂抹", "Smudge"), "soften" => tr("柔化", "Soften"), "blur" => tr("模糊", "Blur"),
        "eraser" => tr("橡皮", "Eraser"), "soft-eraser" => tr("软橡皮", "Soft eraser"), "kneaded" => tr("可塑橡皮", "Kneaded eraser"),
        other => return other.to_string(),
    }.to_string()
}
pub fn brush_group(g: &str) -> &'static str {
    match g { "pens" => tr("钢笔", "Pens"), "pencils" => tr("铅笔类", "Pencils"), "paint" => tr("颜料", "Paint"), "effects" => tr("特效", "Effects"), "blend" => tr("混合类", "Blending"), "erasers" => tr("橡皮类", "Erasers"), _ => tr("我的画笔", "My brushes") }
}
pub fn blend(b: Blend) -> &'static str {
    match b {
        Blend::Through => tr("穿透", "Pass through"), Blend::Normal => tr("正常", "Normal"), Blend::Darken => tr("变暗", "Darken"), Blend::Multiply => tr("正片叠底", "Multiply"), Blend::ColorBurn => tr("颜色加深", "Colour burn"), Blend::LinearBurn => tr("线性加深", "Linear burn"),
        Blend::Lighten => tr("变亮", "Lighten"), Blend::Screen => tr("滤色", "Screen"), Blend::ColorDodge => tr("颜色减淡", "Colour dodge"), Blend::Add => tr("相加", "Add (glow)"), Blend::Overlay => tr("叠加", "Overlay"), Blend::SoftLight => tr("柔光", "Soft light"),
        Blend::HardLight => tr("强光", "Hard light"), Blend::VividLight => tr("亮光", "Vivid light"), Blend::Difference => tr("差值", "Difference"), Blend::Exclusion => tr("排除", "Exclusion"), Blend::Subtract => tr("减去", "Subtract"), Blend::Divide => tr("划分", "Divide"),
        Blend::Hue => tr("色相", "Hue"), Blend::Saturation => tr("饱和度", "Saturation"), Blend::Color => tr("颜色", "Colour"), Blend::Luminosity => tr("明度", "Luminosity"),
    }
}
pub fn effect(name: &str) -> &'static str {
    match name {
        "outline" => tr("描边", "Outline"), "shadow" => tr("投影", "Drop shadow"), "inner-shadow" => tr("内阴影", "Inner shadow"), "glow" => tr("外发光", "Glow"), "inner-glow" => tr("内发光", "Inner glow"), "bevel" => tr("浮雕", "Bevel"),
        "layer-color" => tr("图层颜色", "Layer colour"), "overlay" => tr("颜色覆盖", "Colour overlay"), "gradient-overlay" => tr("渐变覆盖", "Gradient overlay"), "blur" => tr("高斯模糊", "Gaussian blur"), "motion-blur" => tr("动感模糊", "Motion blur"), "tone" => tr("网点", "Screentone"),
        "water-edge" => tr("水彩边缘", "Watercolour edge"), "paper" => tr("纸张纹理", "Paper texture"), "lines" => tr("提取线条", "Extract lines"), "adjust" => tr("颜色调整", "Colour adjustment"), "posterize" => tr("色调分离", "Posterize"), "invert" => tr("反相", "Invert"),
        "threshold" => tr("阈值", "Threshold"), "pixelate" => tr("像素化", "Pixelate"), "shift" => tr("色彩偏移", "Colour shift"), "noise" => tr("杂色", "Noise"), _ => tr("效果", "Effect"),
    }
}
/// What undo would take back.
pub fn step(what: &str) -> &'static str {
    match what {
        "stroke" => tr("笔画", "Stroke"), "shape" => tr("图形", "Shape"), "fill" | "bucket" => tr("填充", "Fill"), "clear" => tr("清除", "Clear"), "select" => tr("选区", "Selection"), "move" => tr("移动", "Move"),
        "add-layer" => tr("新建图层", "New layer"), "remove-layer" => tr("删除图层", "Delete layer"), "duplicate-layer" => tr("复制图层", "Duplicate layer"), "move-layer" => tr("移动图层", "Move layer"), "group" | "ungroup" => tr("图层组", "Layer group"),
        "rasterize" => tr("栅格化", "Turn into pixels"), "merge" => tr("合并图层", "Merge layers"), "mask" => tr("蒙版", "Mask"), "crop" | "resize" | "turn" | "mirror" => tr("画布设置", "Canvas"), "pose" => tr("姿势", "Pose"), "camera" => tr("镜头", "Camera"), "effect" => tr("效果", "Effect"),
        _ => tr("图层设置", "Layer settings"),
    }
}

// ---------------------------------------------------------------- figures

pub fn ready(r: Ready) -> &'static str {
    match r {
        Ready::Stand => tr("站立", "Standing"), Ready::Weight => tr("重心", "At ease"), Ready::Hips => tr("叉腰", "Hands on hips"), Ready::Crossed => tr("抱臂", "Arms crossed"), Ready::Think => tr("思考", "Thinking"), Ready::Wave => tr("挥手", "Waving"),
        Ready::Point => tr("指向", "Pointing"), Ready::Cheer => tr("欢呼", "Cheering"), Ready::Walk => tr("走路", "Walking"), Ready::Run => tr("跑步", "Running"), Ready::Jump => tr("跳跃", "Jumping"), Ready::Sit => tr("坐着", "Sitting"),
        Ready::SitFloor => tr("坐在地上", "On the floor"), Ready::Lotus => tr("盘腿", "Cross-legged"), Ready::Kneel => tr("跪坐", "Kneeling"), Ready::OneKnee => tr("单膝跪", "On one knee"), Ready::Crouch => tr("蹲下", "Crouching"), Ready::Lie => tr("躺下", "Lying"),
        Ready::Guard => tr("格斗架势", "On guard"), Ready::Punch => tr("出拳", "Punch"), Ready::Kick => tr("踢腿", "Kick"), Ready::Sword => tr("持剑", "With a sword"), Ready::Dance => tr("跳舞", "Dancing"), Ready::Fly => tr("飞行", "Flying"),
        Ready::Back => tr("回头", "Looking back"), Ready::TPose => tr("T 形", "T-pose"), Ready::APose => tr("A 形", "A-pose"),
    }
}
pub fn hand(h: Hand) -> &'static str {
    match h { Hand::Relaxed => tr("放松", "Relaxed"), Hand::Open => tr("张开手", "Open"), Hand::Fist => tr("拳头", "Fist"), Hand::Point => tr("指点", "Pointing"), Hand::Peace => tr("剪刀手", "Peace"), Hand::ThumbUp => tr("点赞", "Thumb up"), Hand::Ok => tr("OK 手势", "OK"), Hand::Grip => tr("握住", "Holding"), Hand::Claw => tr("爪形", "Claw") }
}
pub fn prop(p: Prop) -> &'static str {
    match p { Prop::Box => tr("方盒", "Box"), Prop::Ball => tr("球", "Ball"), Prop::Cylinder => tr("圆柱", "Cylinder"), Prop::Cone => tr("圆锥", "Cone"), Prop::Panel => tr("平板", "Panel"), Prop::Stairs => tr("楼梯", "Stairs"), Prop::Chair => tr("椅子", "Chair"), Prop::Stool => tr("凳子", "Stool"), Prop::Table => tr("桌子", "Table"), Prop::Sword => tr("剑", "Sword"), Prop::Staff => tr("长棍", "Staff"), Prop::Phone => tr("手机", "Phone") }
}
/// A part of a body: "Left hand".
pub fn part(r: Role) -> String {
    let name = match r.left() {
        Role::HIPS => tr("髋部", "Hips"), Role::SPINE => tr("腰椎", "Waist"), Role::CHEST | Role::UPPER_CHEST => tr("胸廓", "Chest"), Role::NECK => tr("脖子", "Neck"), Role::HEAD => tr("头", "Head"),
        Role::SHOULDER => tr("肩膀", "shoulder"), Role::UPPER_ARM => tr("上臂", "upper arm"), Role::LOWER_ARM => tr("前臂", "forearm"), Role::HAND => tr("手掌", "hand"), Role::UPPER_LEG => tr("大腿", "thigh"), Role::LOWER_LEG => tr("小腿", "lower leg"), Role::FOOT => tr("脚", "foot"), Role::TOES => tr("脚趾", "toes"),
        _ => match r.as_finger().map_or(0, |f| f.0) { 0 => tr("拇指关节", "thumb"), 1 => tr("食指关节", "index finger"), 2 => tr("中指关节", "middle finger"), 3 => tr("无名指关节", "ring finger"), _ => tr("小指关节", "little finger") },
    };
    if r == r.other() { return name.into() }
    format!("{} {name}", if r.is_right() { tr("右侧", "Right") } else { tr("左侧", "Left") })
}
/// An expression as its maker called it, or what that means.
pub fn feel(name: &str) -> String {
    let n = name.trim();
    match n.to_lowercase().as_str() {
        "まばたき" | "blink" | "眨眼" => tr("闭眼", "Eyes shut"), "笑い" | "ウィンク笑" => tr("笑着闭眼", "Smiling eyes"), "ウィンク" | "blink_l" | "blinkleft" => tr("左眼眨", "Wink left"), "ウィンク右" | "blink_r" | "blinkright" => tr("右眼眨", "Wink right"), "ウィンク２" | "ウィンク2" => tr("左眼笑眨", "Smiling wink left"), "ウィンク２右" | "ｳｨﾝｸ２右" | "ウィンク2右" => tr("右眼笑眨", "Smiling wink right"),
        "びっくり" | "surprised" => tr("惊讶", "Surprised"), "じと目" | "jito" => tr("半闭眼", "Half-shut eyes"), "ｷﾘｯ" | "キリッ" | "きりっ" => tr("坚定", "Sharp eyes"), "なごみ" => tr("安详", "At peace"), "はぅ" => tr("紧闭眼", "Squeezed shut"), "瞳小" => tr("小瞳孔", "Small pupils"), "瞳大" => tr("大瞳孔", "Large pupils"), "悲しむ" | "悲しい" | "哀しい" | "sad" | "sorrow" => tr("悲伤", "Sad"),
        "真面目" => tr("认真", "Serious"), "困る" => tr("为难", "Troubled"), "怒り" | "angry" => tr("生气", "Angry"), "にこり" => tr("眉笑", "Cheerful"), "上" => tr("抬高", "Up"), "下" => tr("压低", "Down"),
        "あ" | "aa" | "a" => tr("嘴：啊", "Mouth: a"), "い" | "ih" | "i" => tr("嘴：衣", "Mouth: i"), "う" | "ou" | "u" => tr("嘴：乌", "Mouth: u"), "え" | "ee" | "e" => tr("嘴：诶", "Mouth: e"), "お" | "oh" | "o" => tr("嘴：哦", "Mouth: o"), "ん" => tr("嘴：嗯", "Mouth: closed"), "あ２" | "あ2" => tr("嘴：啊（大）", "Mouth: a, wide"), "ワ" => tr("开口笑", "Open smile"),
        "にやり" => tr("坏笑", "Smirk"), "にやり２" | "にやり2" => tr("坏笑 2", "Smirk 2"), "にっこり" | "happy" | "joy" | "fun" => tr("微笑", "Smile"), "ぺろっ" => tr("吐舌", "Tongue out"), "てへぺろ" => tr("调皮吐舌", "Cheeky"), "口角上げ" => tr("嘴角上扬", "Mouth corners up"), "口角下げ" => tr("嘴角下垂", "Mouth corners down"), "口横広げ" => tr("嘴变宽", "Mouth wider"), "むっ" => tr("撅嘴", "Pout"), "∧" => tr("嘴向下弯", "Mouth ∧"), "□" => tr("方嘴", "Square mouth"),
        "照れ" | "頬染め" => tr("脸红", "Blush"), "涙" | "泪" => tr("眼泪", "Tears"), "青ざめる" => tr("脸色发青", "Gone pale"), "relaxed" => tr("放松表情", "Relaxed face"),
        _ => return n.to_string(),
    }.into()
}
/// Why a model can't be read, for the reasons one meets.
pub fn model_error(e: &str) -> String {
    match e {
        "the zip has a password: take the files out of it first" => tr("压缩包有密码：先解压再打开", "The zip has a password: take the files out of it first").into(), "there is no 3D model in the zip" => tr("压缩包里没有 3D 模型", "There is no 3D model in the zip").into(), "the file is too large" => tr("文件太大", "The file is too large").into(),
        e => e.to_string(),
    }
}
