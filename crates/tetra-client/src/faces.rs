use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy_egui::egui;
use tetra_core::NpcRole;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NpcMood {
    Neutral,
    Warm,
    Guarded,
    Suspicious,
    Grim,
    Startled,
}

impl NpcMood {
    pub fn label(self) -> &'static str {
        match self {
            NpcMood::Neutral => "ATTENTIVE",
            NpcMood::Warm => "CORDIAL",
            NpcMood::Guarded => "GUARDED",
            NpcMood::Suspicious => "SUSPICIOUS",
            NpcMood::Grim => "SEVERE",
            NpcMood::Startled => "STARTLED",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HairStyle {
    ShortCropped,
    SweptSide,
    NordicBun,
    ForFemCowl,
    VegabVisorHelmet,
    MinerHardhat,
    KnitCap,
}

#[derive(Debug, Clone)]
pub struct FaceRecipe {
    pub skin_base: [u8; 3],
    pub skin_shadow: [u8; 3],
    pub skin_highlight: [u8; 3],
    pub hair_color: [u8; 3],
    pub eye_color: [u8; 3],
    pub lip_color: [u8; 3],
    pub coat_color: [u8; 3],
    pub accent_color: [u8; 3],
    pub hair_style: HairStyle,
    pub beard: bool,
    pub scar: bool,
    pub goggles: bool,
    pub soot: bool,
    pub vaagi_glow: bool,
    pub jaw_width: f32,
}

pub fn face_recipe_for_npc(npc_id: &str, role: NpcRole) -> FaceRecipe {
    let base = match role {
        NpcRole::MolstadtCitizen => FaceRecipe {
            skin_base: [204, 168, 144],
            skin_shadow: [148, 112, 92],
            skin_highlight: [232, 198, 174],
            hair_color: [96, 72, 52],
            eye_color: [86, 122, 146],
            lip_color: [156, 98, 92],
            coat_color: [48, 60, 74],
            accent_color: [168, 134, 78],
            hair_style: HairStyle::SweptSide,
            beard: false,
            scar: false,
            goggles: false,
            soot: false,
            vaagi_glow: false,
            jaw_width: 0.94,
        },
        NpcRole::Shopkeeper => FaceRecipe {
            skin_base: [212, 174, 150],
            skin_shadow: [152, 118, 96],
            skin_highlight: [236, 204, 180],
            hair_color: [166, 128, 76],
            eye_color: [94, 138, 112],
            lip_color: [162, 102, 96],
            coat_color: [70, 68, 56],
            accent_color: [198, 156, 82],
            hair_style: HairStyle::NordicBun,
            beard: false,
            scar: false,
            goggles: false,
            soot: false,
            vaagi_glow: false,
            jaw_width: 0.88,
        },
        NpcRole::FornFemCleric => FaceRecipe {
            skin_base: [196, 164, 144],
            skin_shadow: [132, 102, 88],
            skin_highlight: [222, 192, 170],
            hair_color: [112, 108, 104],
            eye_color: [130, 144, 158],
            lip_color: [140, 92, 90],
            coat_color: [78, 34, 44],
            accent_color: [204, 164, 88],
            hair_style: HairStyle::ForFemCowl,
            beard: true,
            scar: false,
            goggles: false,
            soot: false,
            vaagi_glow: false,
            jaw_width: 0.96,
        },
        NpcRole::SlumScavenger => FaceRecipe {
            skin_base: [184, 144, 118],
            skin_shadow: [122, 90, 72],
            skin_highlight: [210, 172, 146],
            hair_color: [44, 38, 34],
            eye_color: [98, 88, 66],
            lip_color: [138, 86, 78],
            coat_color: [52, 58, 48],
            accent_color: [154, 118, 68],
            hair_style: HairStyle::KnitCap,
            beard: false,
            scar: true,
            goggles: false,
            soot: true,
            vaagi_glow: false,
            jaw_width: 0.90,
        },
        NpcRole::VegabWarden => FaceRecipe {
            skin_base: [198, 164, 142],
            skin_shadow: [134, 104, 88],
            skin_highlight: [226, 194, 172],
            hair_color: [142, 122, 92],
            eye_color: [78, 118, 142],
            lip_color: [142, 94, 88],
            coat_color: [96, 72, 36],
            accent_color: [218, 168, 64],
            hair_style: HairStyle::VegabVisorHelmet,
            beard: false,
            scar: true,
            goggles: true,
            soot: false,
            vaagi_glow: false,
            jaw_width: 1.0,
        },
        NpcRole::ChasmaMiner => FaceRecipe {
            skin_base: [176, 134, 108],
            skin_shadow: [112, 80, 62],
            skin_highlight: [202, 160, 134],
            hair_color: [38, 32, 28],
            eye_color: [92, 74, 58],
            lip_color: [132, 82, 74],
            coat_color: [86, 56, 38],
            accent_color: [204, 138, 56],
            hair_style: HairStyle::MinerHardhat,
            beard: true,
            scar: true,
            goggles: true,
            soot: true,
            vaagi_glow: false,
            jaw_width: 1.02,
        },
        NpcRole::FjellvikHoldout => FaceRecipe {
            skin_base: [206, 170, 148],
            skin_shadow: [144, 110, 92],
            skin_highlight: [232, 198, 176],
            hair_color: [176, 136, 78],
            eye_color: [82, 136, 162],
            lip_color: [152, 96, 90],
            coat_color: [44, 58, 72],
            accent_color: [178, 152, 112],
            hair_style: HairStyle::KnitCap,
            beard: true,
            scar: false,
            goggles: false,
            soot: false,
            vaagi_glow: false,
            jaw_width: 0.98,
        },
        NpcRole::VaagiDrifter => FaceRecipe {
            skin_base: [192, 162, 148],
            skin_shadow: [122, 98, 92],
            skin_highlight: [218, 192, 178],
            hair_color: [164, 172, 180],
            eye_color: [64, 214, 224],
            lip_color: [134, 90, 92],
            coat_color: [38, 46, 48],
            accent_color: [72, 196, 204],
            hair_style: HairStyle::ForFemCowl,
            beard: false,
            scar: true,
            goggles: false,
            soot: false,
            vaagi_glow: true,
            jaw_width: 0.88,
        },
    };

    // Individualize named citizens so every NPC looks recognizably different
    let mut r = base;
    match npc_id {
        "npc_matteo" => {
            r.skin_base = [194, 152, 124];
            r.hair_color = [42, 34, 30];
            r.beard = true;
        }
        "npc_katrin" => {
            r.hair_color = [62, 42, 36];
            r.hair_style = HairStyle::NordicBun;
        }
        "npc_erik" => {
            r.hair_color = [184, 154, 94];
            r.beard = true;
            r.jaw_width = 1.0;
        }
        "npc_tomas" => {
            r.beard = true;
            r.hair_style = HairStyle::ShortCropped;
        }
        "npc_freja" => {
            r.beard = false;
            r.hair_style = HairStyle::NordicBun;
            r.hair_color = [194, 156, 86];
        }
        "npc_ingrid" => {
            r.hair_color = [152, 144, 134];
            r.coat_color = [56, 72, 86];
        }
        "npc_beka" => {
            r.beard = false;
            r.skin_base = [202, 166, 144];
            r.hair_color = [132, 72, 48];
        }
        _ => {}
    }
    r
}

fn blend_px(dst: &mut [u8; 4], src: [u8; 3], alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    dst[0] = (dst[0] as f32 * (1.0 - a) + src[0] as f32 * a) as u8;
    dst[1] = (dst[1] as f32 * (1.0 - a) + src[1] as f32 * a) as u8;
    dst[2] = (dst[2] as f32 * (1.0 - a) + src[2] as f32 * a) as u8;
    dst[3] = 255;
}

/// Generates an artistic painted 128x128 face plate texture for 3D heads.
pub fn make_3d_face_texture(recipe: &FaceRecipe) -> Image {
    let size = 128usize;
    let mut data = vec![0u8; size * size * 4];

    for y in 0..size {
        let ny = 1.0 - (y as f32 / (size - 1) as f32);
        for x in 0..size {
            let nx = x as f32 / size as f32;
            let dx = nx - 0.5;
            let mut px = [recipe.skin_base[0], recipe.skin_base[1], recipe.skin_base[2], 255];

            // Painterly cheekbone & jaw contour shadow
            let rim = (dx.abs() * 1.9).powf(2.2) + ((ny - 0.45).max(0.0) * 1.2).powf(2.0);
            blend_px(&mut px, recipe.skin_shadow, (rim * 0.42).min(0.65));

            // Forehead/nose bridge warm light
            let bridge = 1.0 - ((dx * 4.5).powi(2) + ((ny - 0.42) * 3.0).powi(2)).min(1.0);
            blend_px(&mut px, recipe.skin_highlight, bridge * 0.25);

            // Hair / headgear top fringe
            let fringe_y = match recipe.hair_style {
                HairStyle::ForFemCowl => 0.22,
                HairStyle::VegabVisorHelmet | HairStyle::MinerHardhat => 0.24,
                HairStyle::KnitCap => 0.21,
                _ => 0.16 + ((nx * 14.0).sin() * 0.025),
            };
            if ny < fringe_y {
                let col = match recipe.hair_style {
                    HairStyle::ForFemCowl | HairStyle::VegabVisorHelmet | HairStyle::MinerHardhat | HairStyle::KnitCap => {
                        recipe.coat_color
                    }
                    _ => recipe.hair_color,
                };
                blend_px(&mut px, col, 1.0);
            }

            // Forehead goggles band if miner/warden
            if recipe.goggles && (0.20..=0.29).contains(&ny) {
                blend_px(&mut px, [34, 38, 42], 0.92);
                if (0.24..=0.43).contains(&nx) || (0.57..=0.76).contains(&nx) {
                    blend_px(&mut px, recipe.accent_color, 0.72);
                }
            }

            // Expressive brows
            if (0.35..=0.39).contains(&ny) && ((0.22..=0.41).contains(&nx) || (0.59..=0.78).contains(&nx)) {
                blend_px(&mut px, recipe.hair_color, 0.9);
            }

            // Eyes (sclera + colored iris + pupil + glint)
            for ex in [0.32f32, 0.68] {
                let edx = (nx - ex) / 0.085;
                let edy = (ny - 0.46) / 0.052;
                let d2 = edx * edx + edy * edy;
                if d2 < 1.0 {
                    blend_px(&mut px, [226, 224, 218], 0.95);
                    let id2 = ((nx - ex) / 0.044).powi(2) + ((ny - 0.465) / 0.044).powi(2);
                    if id2 < 1.0 {
                        blend_px(&mut px, recipe.eye_color, 1.0);
                        let pd2 = ((nx - ex) / 0.020).powi(2) + ((ny - 0.465) / 0.020).powi(2);
                        if pd2 < 1.0 {
                            blend_px(&mut px, [16, 18, 22], 1.0);
                        }
                        if (nx - (ex - 0.015)).abs() < 0.012 && (ny - 0.448).abs() < 0.012 {
                            blend_px(&mut px, [252, 252, 255], 0.95);
                        }
                    }
                    // Upper eyelid line
                    if ny < 0.435 {
                        blend_px(&mut px, [36, 28, 26], 0.85);
                    }
                }
            }

            // Sculpted nose shadow
            if (0.48..=0.64).contains(&ny) && dx.abs() < 0.032 {
                blend_px(&mut px, recipe.skin_shadow, 0.45);
            }
            if (0.62..=0.66).contains(&ny) && dx.abs() < 0.055 {
                blend_px(&mut px, recipe.skin_shadow, 0.60);
            }

            // Cheek soot / scar marks
            if recipe.soot && ((nx - 0.24).powi(2) + (ny - 0.64).powi(2) < 0.014) {
                blend_px(&mut px, [42, 34, 30], 0.45);
            }
            if recipe.scar && (nx - (0.64 + (ny - 0.46) * 0.35)).abs() < 0.012 && (0.44..=0.64).contains(&ny) {
                blend_px(&mut px, [142, 72, 68], 0.85);
            }

            // Beard / lower jaw stubble
            if recipe.beard && ny > 0.68 && (dx.abs() < 0.34 - (ny - 0.68) * 0.45) {
                blend_px(&mut px, recipe.hair_color, 0.72);
            }

            // Sculpted lips / mouth line
            if (0.74..=0.78).contains(&ny) && dx.abs() < 0.13 {
                blend_px(&mut px, recipe.lip_color, 0.88);
                if (0.755..=0.766).contains(&ny) {
                    blend_px(&mut px, [58, 34, 34], 0.85);
                }
            }

            let idx = (y * size + x) * 4;
            data[idx..idx + 4].copy_from_slice(&px);
        }
    }

    let mut img = Image::new(
        Extent3d {
            width: size as u32,
            height: size as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::linear();
    img
}

fn c32(rgb: [u8; 3]) -> egui::Color32 {
    egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// Renders an iterable, reactive painted NPC portrait inside the FNV-style dialogue modal.
/// Reacts in real time to cursor position (eye tracking), blinking, speech amplitude, and mood.
pub fn render_reactive_portrait(
    ui: &mut egui::Ui,
    recipe: &FaceRecipe,
    mood: NpcMood,
    time_secs: f32,
    talk_remaining: f32,
    cursor_offset: egui::Vec2,
) {
    let size = egui::vec2(182.0, 224.0);
    let (resp, painter) = ui.allocate_painter(size, egui::Sense::hover());
    let rect = resp.rect;

    // 1. Chiaroscuro atmospheric frame
    painter.rect_filled(rect, 4.0, egui::Color32::from_rgb(15, 18, 23));
    let glow_col = if recipe.vaagi_glow {
        egui::Color32::from_rgba_unmultiplied(64, 196, 204, 48)
    } else {
        egui::Color32::from_rgba_unmultiplied(
            recipe.accent_color[0],
            recipe.accent_color[1],
            recipe.accent_color[2],
            36,
        )
    };
    painter.circle_filled(rect.center() + egui::vec2(0.0, -14.0), 76.0, glow_col);

    // Subtle breathing / idle head bob
    let idle_y = (time_secs * 1.9).sin() * 1.6;
    let cx = rect.center().x;
    let cy = rect.center().y - 12.0 + idle_y;

    // 2. Back hair / cowl silhouette behind shoulders
    if matches!(recipe.hair_style, HairStyle::ForFemCowl) {
        painter.circle_filled(egui::pos2(cx, cy - 8.0), 54.0, c32(recipe.coat_color));
    }

    // 3. Shoulders & Coat + Collar
    let shoulder_rect =
        egui::Rect::from_center_size(egui::pos2(cx, cy + 78.0), egui::vec2(146.0, 74.0));
    painter.rect_filled(shoulder_rect, 24.0, c32(recipe.coat_color));
    painter.rect_filled(
        egui::Rect::from_center_size(egui::pos2(cx, cy + 56.0), egui::vec2(52.0, 26.0)),
        6.0,
        c32(recipe.accent_color),
    );

    // 4. Neck & Jaw/Head base
    painter.rect_filled(
        egui::Rect::from_center_size(egui::pos2(cx, cy + 40.0), egui::vec2(30.0, 32.0)),
        4.0,
        c32(recipe.skin_shadow),
    );
    let head_w = 80.0 * recipe.jaw_width;
    let head_rect = egui::Rect::from_center_size(egui::pos2(cx, cy - 4.0), egui::vec2(head_w, 98.0));
    painter.rect_filled(head_rect, 26.0, c32(recipe.skin_shadow));
    painter.rect_filled(
        egui::Rect::from_center_size(
            egui::pos2(cx - 2.0, cy - 8.0),
            egui::vec2(head_w - 8.0, 86.0),
        ),
        24.0,
        c32(recipe.skin_base),
    );
    // Warm cheekbone rim highlight
    painter.circle_filled(
        egui::pos2(cx - 18.0, cy + 6.0),
        14.0,
        egui::Color32::from_rgba_unmultiplied(
            recipe.skin_highlight[0],
            recipe.skin_highlight[1],
            recipe.skin_highlight[2],
            90,
        ),
    );

    // Ears
    for side in [-1.0f32, 1.0] {
        painter.circle_filled(
            egui::pos2(cx + side * (head_w * 0.5 + 1.5), cy - 2.0),
            7.5,
            c32(recipe.skin_shadow),
        );
    }

    // 5. Cheek soot / battle scar
    if recipe.soot {
        painter.circle_filled(
            egui::pos2(cx - 21.0, cy + 12.0),
            9.5,
            egui::Color32::from_rgba_unmultiplied(36, 30, 28, 110),
        );
    }
    if recipe.scar {
        painter.line_segment(
            [egui::pos2(cx + 12.0, cy - 12.0), egui::pos2(cx + 25.0, cy + 14.0)],
            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(148, 72, 68)),
        );
    }

    // 6. Beard overlay if bearded
    if recipe.beard {
        painter.rect_filled(
            egui::Rect::from_center_size(egui::pos2(cx, cy + 28.0), egui::vec2(head_w * 0.84, 34.0)),
            14.0,
            c32(recipe.hair_color),
        );
    }

    // 7. Reactive Eye Gaze + Natural Blink + Mood Brows
    let look_x = (cursor_offset.x / 180.0).clamp(-1.0, 1.0) * 3.2;
    let look_y = (cursor_offset.y / 180.0).clamp(-1.0, 1.0) * 2.2;
    let blink_cycle = time_secs.rem_euclid(4.3);
    let blinking = blink_cycle > 4.16 || (talk_remaining > 0.0 && mood == NpcMood::Startled && blink_cycle < 0.06);

    let (brow_tilt, brow_lift, eye_h) = match mood {
        NpcMood::Neutral => (0.0f32, 0.0f32, 7.5f32),
        NpcMood::Warm => (-2.0, -2.5, 8.0),
        NpcMood::Guarded => (2.5, 1.0, 6.0),
        NpcMood::Suspicious => (4.0, 1.5, 5.2),
        NpcMood::Grim => (5.0, 2.5, 5.5),
        NpcMood::Startled => (-3.5, -5.0, 9.5),
    };

    for side in [-1.0f32, 1.0] {
        let ex = cx + side * 16.5;
        let ey = cy - 10.0;

        // Eye socket shading
        painter.circle_filled(
            egui::pos2(ex, ey),
            10.5,
            egui::Color32::from_rgba_unmultiplied(
                recipe.skin_shadow[0],
                recipe.skin_shadow[1],
                recipe.skin_shadow[2],
                125,
            ),
        );

        if blinking {
            painter.line_segment(
                [egui::pos2(ex - 8.5, ey), egui::pos2(ex + 8.5, ey)],
                egui::Stroke::new(2.2_f32, egui::Color32::from_rgb(38, 28, 26)),
            );
        } else {
            let sclera_rect =
                egui::Rect::from_center_size(egui::pos2(ex, ey), egui::vec2(17.0, eye_h * 1.4));
            painter.rect_filled(sclera_rect, 5.0, egui::Color32::from_rgb(230, 228, 222));

            let pupil_pos = egui::pos2(ex + look_x, ey + look_y * 0.7);
            let iris_col = if recipe.vaagi_glow {
                let pulse = ((time_secs * 3.5).sin() * 25.0) as i16;
                egui::Color32::from_rgb(
                    (70 + pulse).clamp(30, 140) as u8,
                    (210 + pulse).clamp(160, 255) as u8,
                    232,
                )
            } else {
                c32(recipe.eye_color)
            };
            painter.circle_filled(pupil_pos, 4.6, iris_col);
            painter.circle_filled(pupil_pos, 2.2, egui::Color32::from_rgb(16, 18, 22));
            painter.circle_filled(
                pupil_pos + egui::vec2(-1.5, -1.6),
                1.2,
                egui::Color32::from_rgb(252, 252, 255),
            );
        }

        // Expressive brow
        let inner_x = ex - side * 8.0;
        let outer_x = ex + side * 9.0;
        let inner_y = ey - 10.5 + brow_lift + brow_tilt;
        let outer_y = ey - 10.5 + brow_lift - brow_tilt * 0.4;
        painter.line_segment(
            [egui::pos2(inner_x, inner_y), egui::pos2(outer_x, outer_y)],
            egui::Stroke::new(3.2_f32, c32(recipe.hair_color)),
        );
    }

    // 8. Sculpted nose ridge + tip shadow
    painter.line_segment(
        [egui::pos2(cx, cy - 10.0), egui::pos2(cx + 2.0, cy + 9.0)],
        egui::Stroke::new(2.4_f32, c32(recipe.skin_shadow)),
    );
    painter.line_segment(
        [egui::pos2(cx - 4.0, cy + 10.0), egui::pos2(cx + 4.5, cy + 10.0)],
        egui::Stroke::new(2.2_f32, c32(recipe.skin_shadow)),
    );

    // 9. Speaking-animated + mood-reactive mouth
    let speak_open = if talk_remaining > 0.0 {
        ((time_secs * 16.0).sin().abs() * 0.65 + (time_secs * 23.0).cos().abs() * 0.35) * 6.5
    } else {
        0.0
    };
    let corner_dy = match mood {
        NpcMood::Warm => -2.2,
        NpcMood::Grim | NpcMood::Suspicious => 2.2,
        _ => 0.0,
    };
    let my = cy + 23.0;
    if speak_open > 1.0 {
        painter.rect_filled(
            egui::Rect::from_center_size(egui::pos2(cx, my), egui::vec2(20.0, speak_open + 2.5)),
            4.0,
            egui::Color32::from_rgb(56, 26, 28),
        );
        painter.rect_stroke(
            egui::Rect::from_center_size(egui::pos2(cx, my), egui::vec2(21.0, speak_open + 3.0)),
            4.0,
            egui::Stroke::new(1.5_f32, c32(recipe.lip_color)),
            egui::StrokeKind::Outside,
        );
    } else {
        painter.line_segment(
            [egui::pos2(cx - 11.0, my + corner_dy), egui::pos2(cx, my)],
            egui::Stroke::new(2.6_f32, c32(recipe.lip_color)),
        );
        painter.line_segment(
            [egui::pos2(cx, my), egui::pos2(cx + 11.0, my + corner_dy)],
            egui::Stroke::new(2.6_f32, c32(recipe.lip_color)),
        );
    }

    // 10. Hair crown / Headgear / Goggles
    match recipe.hair_style {
        HairStyle::VegabVisorHelmet | HairStyle::MinerHardhat => {
            painter.rect_filled(
                egui::Rect::from_center_size(egui::pos2(cx, cy - 42.0), egui::vec2(head_w + 10.0, 32.0)),
                14.0,
                c32(recipe.coat_color),
            );
            painter.rect_filled(
                egui::Rect::from_center_size(egui::pos2(cx, cy - 28.0), egui::vec2(head_w + 14.0, 7.0)),
                2.0,
                c32(recipe.accent_color),
            );
        }
        HairStyle::ForFemCowl => {
            painter.rect_filled(
                egui::Rect::from_center_size(egui::pos2(cx, cy - 46.0), egui::vec2(head_w + 14.0, 26.0)),
                10.0,
                c32(recipe.coat_color),
            );
        }
        HairStyle::KnitCap => {
            painter.rect_filled(
                egui::Rect::from_center_size(egui::pos2(cx, cy - 42.0), egui::vec2(head_w + 6.0, 30.0)),
                12.0,
                c32(recipe.coat_color),
            );
        }
        HairStyle::NordicBun => {
            painter.circle_filled(egui::pos2(cx, cy - 58.0), 14.0, c32(recipe.hair_color));
            painter.rect_filled(
                egui::Rect::from_center_size(egui::pos2(cx, cy - 42.0), egui::vec2(head_w + 4.0, 26.0)),
                12.0,
                c32(recipe.hair_color),
            );
        }
        HairStyle::SweptSide | HairStyle::ShortCropped => {
            painter.rect_filled(
                egui::Rect::from_center_size(egui::pos2(cx, cy - 42.0), egui::vec2(head_w + 6.0, 28.0)),
                12.0,
                c32(recipe.hair_color),
            );
        }
    }

    if recipe.goggles {
        for side in [-1.0f32, 1.0] {
            painter.circle_filled(
                egui::pos2(cx + side * 16.0, cy - 30.0),
                9.0,
                egui::Color32::from_rgb(38, 42, 46),
            );
            painter.circle_filled(
                egui::pos2(cx + side * 16.0, cy - 30.0),
                6.2,
                egui::Color32::from_rgba_unmultiplied(212, 168, 86, 170),
            );
        }
    }

    // 11. Border & bottom mood tag bar
    let bar = egui::Rect::from_min_max(
        egui::pos2(rect.min.x, rect.max.y - 24.0),
        rect.max,
    );
    painter.rect_filled(bar, 0.0, egui::Color32::from_rgba_unmultiplied(10, 12, 15, 220));
    painter.text(
        bar.center(),
        egui::Align2::CENTER_CENTER,
        if talk_remaining > 0.0 {
            "SPEAKING"
        } else {
            mood.label()
        },
        egui::FontId::monospace(10.5),
        c32(recipe.accent_color),
    );
    painter.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.2_f32, egui::Color32::from_rgb(76, 82, 92)),
        egui::StrokeKind::Inside,
    );
}
