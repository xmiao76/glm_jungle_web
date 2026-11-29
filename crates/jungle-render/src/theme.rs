//! The palette of the game: one set of colours for the board, the pieces, the overlays
//! and the standalone shell, which reads the same values through [`Theme::css`].
use crate::canvas::{Rgba, hex};

/// Every colour the renderer uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// The two shades land alternates between, like a mown lawn.
    pub land_a: Rgba,
    pub land_b: Rgba,
    /// Blades and speckles on the land.
    pub land_dark: Rgba,
    pub land_light: Rgba,
    pub water_top: Rgba,
    pub water_bottom: Rgba,
    pub water_wave: Rgba,
    /// The sandy riverbank where water meets land, and its shaded waterline.
    pub bank: Rgba,
    pub bank_shade: Rgba,
    /// Plants scattered over the board: lily pads on the water, flowers on the land.
    pub lily: Rgba,
    pub lily_dark: Rgba,
    pub petal: Rgba,
    pub pollen: Rgba,
    /// Earth and timber of a trap, with its lattice and studs.
    pub trap_earth: Rgba,
    pub trap_timber: Rgba,
    pub trap_lattice: Rgba,
    pub trap_stud: Rgba,
    /// The den of each side: its ground and the dark of the entrance.
    pub den_red: Rgba,
    pub den_blue: Rgba,
    pub den_dark: Rgba,
    /// Brass trim shared by both dens and both piece rims.
    pub brass: Rgba,
    pub brass_dark: Rgba,
    /// Body of a piece, light at the top-left and dark at the edge.
    pub red_light: Rgba,
    pub red_dark: Rgba,
    pub blue_light: Rgba,
    pub blue_dark: Rgba,
    /// The band that carries a piece's name.
    pub red_band: Rgba,
    pub blue_band: Rgba,
    /// Animal emblems and their fine lines.
    pub emblem: Rgba,
    pub emblem_line: Rgba,
    pub label: Rgba,
    pub shadow: Rgba,
    /// Overlays: selection, last move, destinations.
    pub selection: Rgba,
    pub last_move: Rgba,
    pub destination: Rgba,
    pub capture: Rgba,
    /// The banner that announces a result.
    pub banner: Rgba,
    pub banner_win: Rgba,
    pub banner_draw: Rgba,
    pub banner_text: Rgba,
}

impl Theme {
    /// The game's palette.
    pub fn lantern_jungle() -> Self {
        Self {
            land_a: hex("#6fa357"),
            land_b: hex("#78ab5f"),
            land_dark: hex("#588645"),
            land_light: hex("#96c476"),
            water_top: hex("#3f87b9"),
            water_bottom: hex("#28618f"),
            water_wave: hex("#cdeaf8"),
            bank: hex("#e9d9a6"),
            bank_shade: hex("#b3975e"),
            lily: hex("#5fa652"),
            lily_dark: hex("#3e7a37"),
            petal: hex("#fff7dc"),
            pollen: hex("#ffd35e"),
            trap_earth: hex("#8f7042"),
            trap_timber: hex("#6b5029"),
            trap_lattice: hex("#d9b273"),
            trap_stud: hex("#f1dca4"),
            den_red: hex("#a6352f"),
            den_blue: hex("#34549f"),
            den_dark: hex("#22161a"),
            brass: hex("#e2b65f"),
            brass_dark: hex("#9a7127"),
            red_light: hex("#e6605a"),
            red_dark: hex("#8f1f1f"),
            blue_light: hex("#5f8cf0"),
            blue_dark: hex("#1f3a8c"),
            red_band: hex("#4d0f12"),
            blue_band: hex("#0f1c4a"),
            emblem: hex("#fdf4e3"),
            emblem_line: hex("#2a1c18"),
            label: hex("#fff6e6"),
            shadow: hex("#0c140f"),
            selection: hex("#ffd978"),
            last_move: hex("#ffe08a"),
            destination: hex("#fffbe8"),
            capture: hex("#ff6b3d"),
            banner: hex("#14100d"),
            banner_win: hex("#ffe29a"),
            banner_draw: hex("#e9e4da"),
            banner_text: hex("#d9cdbc"),
        }
    }

    /// The colours the standalone shell styles its panels and controls with, as CSS
    /// custom properties on `:root`, so the page and the board share one palette.
    pub fn css(&self) -> String {
        let mut css = String::from(":root {\n");
        for (name, color) in self.css_variables() {
            let [r, g, b, a] = crate::canvas::to_bytes(color);
            let value = if a == 255 {
                format!("#{r:02x}{g:02x}{b:02x}")
            } else {
                format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
            };
            css.push_str(&format!("  --{name}: {value};\n"));
        }
        css.push_str("}\n");
        css
    }
    /// The palette entries exposed to CSS, with kebab-case names.
    fn css_variables(&self) -> Vec<(&'static str, Rgba)> {
        vec![
            ("land", self.land_a),
            ("land-dark", self.land_dark),
            ("water", self.water_top),
            ("water-deep", self.water_bottom),
            ("bank", self.bank),
            ("trap", self.trap_earth),
            ("brass", self.brass),
            ("brass-dark", self.brass_dark),
            ("red", self.red_light),
            ("red-dark", self.red_dark),
            ("blue", self.blue_light),
            ("blue-dark", self.blue_dark),
            ("selection", self.selection),
            ("capture", self.capture),
            ("banner", self.banner),
            ("ink", self.emblem),
            ("emblem-line", self.emblem_line),
            ("shadow", self.shadow),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_palette_is_fully_opaque_except_where_alpha_is_intended() {
        let theme = Theme::lantern_jungle();
        for (name, color) in [
            ("land", theme.land_a),
            ("water", theme.water_top),
            ("brass", theme.brass),
            ("red", theme.red_light),
            ("blue", theme.blue_dark),
            ("emblem", theme.emblem),
            ("banner", theme.banner),
        ] {
            assert_eq!(color[3], 1.0, "{name}");
            assert!(
                color[..3]
                    .iter()
                    .all(|channel| (0.0..=1.0).contains(channel))
            );
        }
    }

    #[test]
    fn the_two_sides_are_told_apart_by_hue() {
        let theme = Theme::lantern_jungle();
        let red_dominates = |a: Rgba, b: Rgba| a[0] > a[2] && b[0] > b[2];
        let blue_dominates = |a: Rgba, b: Rgba| a[2] > a[0] && b[2] > b[0];
        assert!(red_dominates(theme.red_light, theme.red_dark));
        assert!(blue_dominates(theme.blue_light, theme.blue_dark));
        assert!(red_dominates(theme.den_red, theme.red_band));
        assert!(blue_dominates(theme.den_blue, theme.blue_band));
    }

    /// The page's stylesheet starts by loading `src/palette.css`, which this crate
    /// writes with `cargo run -p jungle-render --bin palette`. A palette changed
    /// without writing the file again would leave the page on the old colours, so the
    /// test reads the file as the page does. Line endings are ignored: a checkout on
    /// Windows may have converted them.
    #[test]
    fn the_page_stylesheet_carries_the_palette() {
        let on_disk = include_str!("../../../src/palette.css").replace("\r\n", "\n");
        assert_eq!(
            on_disk,
            Theme::lantern_jungle().css(),
            "src/palette.css is out of date: run `cargo run -p jungle-render --bin palette`"
        );
    }

    #[test]
    fn css_variables_carry_the_palette_in_kebab_case() {
        let css = Theme::lantern_jungle().css();
        assert!(css.starts_with(":root {\n") && css.ends_with("}\n"));
        assert!(css.contains("--red: #e6605a;"));
        assert!(css.contains("--blue-dark: #1f3a8c;"));
        assert!(css.contains("--water-deep: #28618f;"));
        assert!(css.contains("--bank: #e9d9a6;"));
        assert!(
            css.lines()
                .all(|line| line == ":root {" || line == "}" || line.starts_with("  --"))
        );
    }
}
