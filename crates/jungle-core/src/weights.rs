//! Evaluation weights. The defaults started as the duel-proven set of engine v1.1 and
//! have since been tuned in paired duels at the Arena's node budgets (see
//! `docs/strength-results.md`).
//!
//! Every weight name is listed once, in [`with_weights`]. The lookup by name and the name
//! table are generated from that list; a test checks that the list covers the struct.

/// Calls `$apply` with `$args` followed by every weight name. A macro cannot expand to
/// struct fields, so the struct itself is written out below.
macro_rules! with_weights {
    ($apply:ident $(, $args:tt)*) => {
        $apply!($($args,)*
            value_rat, value_cat, value_dog, value_wolf, value_leopard, value_tiger,
            value_lion, value_elephant, adv_w_rat, adv_w_cat, adv_w_dog, adv_w_wolf,
            adv_w_leopard, adv_w_tiger, adv_w_lion, adv_w_elephant, trap_control_cat,
            trap_control_dog, trap_control_wolf, trap_control_leopard, trap_control_tiger,
            trap_control_lion, home_defense_cat, home_defense_dog, rat_water,
            rat_water_adjacent, ele_water_adjacent, center_file, den_threat, den_defense,
            mobility, rat_ele, race_w, race_max_mat, pst_phase_max, trap_danger_near,
            trap_danger_safe, material_scale, adv_spread, max_den_dist)
    };
}
macro_rules! weight_names {
    ($($name:ident),* $(,)?) => { &[$(stringify!($name)),*] };
}
macro_rules! weight_field {
    ($weights:ident, $key:ident, $($name:ident),* $(,)?) => {
        match $key { $(stringify!($name) => Some(&mut $weights.$name),)* _ => None }
    };
}

/// The evaluation weights, by name. Every field is a finite number.
#[derive(Clone, Debug, PartialEq)]
pub struct Weights {
    pub value_rat: f64,
    pub value_cat: f64,
    pub value_dog: f64,
    pub value_wolf: f64,
    pub value_leopard: f64,
    pub value_tiger: f64,
    pub value_lion: f64,
    pub value_elephant: f64,
    pub adv_w_rat: f64,
    pub adv_w_cat: f64,
    pub adv_w_dog: f64,
    pub adv_w_wolf: f64,
    pub adv_w_leopard: f64,
    pub adv_w_tiger: f64,
    pub adv_w_lion: f64,
    pub adv_w_elephant: f64,
    pub trap_control_cat: f64,
    pub trap_control_dog: f64,
    pub trap_control_wolf: f64,
    pub trap_control_leopard: f64,
    pub trap_control_tiger: f64,
    pub trap_control_lion: f64,
    pub home_defense_cat: f64,
    pub home_defense_dog: f64,
    pub rat_water: f64,
    pub rat_water_adjacent: f64,
    pub ele_water_adjacent: f64,
    pub center_file: f64,
    pub den_threat: f64,
    pub den_defense: f64,
    pub mobility: f64,
    pub rat_ele: f64,
    pub race_w: f64,
    pub race_max_mat: f64,
    pub pst_phase_max: f64,
    pub trap_danger_near: f64,
    pub trap_danger_safe: f64,
    pub material_scale: f64,
    pub adv_spread: f64,
    pub max_den_dist: f64,
}
impl Weights {
    /// Every weight name, in the order the struct declares them.
    pub const NAMES: &'static [&'static str] = with_weights!(weight_names);

    /// The value of the weight called `key`; 0.0 for an unknown name.
    pub fn get(&self, key: &str) -> f64 {
        self.clone().field(key).copied().unwrap_or(0.0)
    }
    /// Sets the weight called `key`. Returns `false` for an unknown name.
    pub fn set(&mut self, key: &str, value: f64) -> bool {
        match self.field(key) {
            Some(weight) => {
                *weight = value;
                true
            }
            None => false,
        }
    }
    fn field(&mut self, key: &str) -> Option<&mut f64> {
        with_weights!(weight_field, self, key)
    }
}
impl Default for Weights {
    fn default() -> Self {
        Self {
            value_rat: 200.0,
            value_cat: 200.0,
            value_dog: 250.0,
            value_wolf: 300.0,
            value_leopard: 400.0,
            value_tiger: 600.0,
            value_lion: 700.0,
            value_elephant: 500.0,
            adv_w_rat: 2.0,
            adv_w_cat: 1.0,
            adv_w_dog: 2.0,
            adv_w_wolf: 2.0,
            adv_w_leopard: 3.0,
            adv_w_tiger: 3.0,
            adv_w_lion: 3.0,
            adv_w_elephant: 2.0,
            trap_control_cat: 4.0,
            trap_control_dog: 4.0,
            trap_control_wolf: 4.0,
            trap_control_leopard: 4.0,
            trap_control_tiger: 6.0,
            trap_control_lion: 6.0,
            home_defense_cat: 4.0,
            home_defense_dog: 6.0,
            rat_water: 6.0,
            rat_water_adjacent: 2.0,
            ele_water_adjacent: -6.0,
            center_file: 2.0,
            den_threat: 8.0,
            den_defense: 6.0,
            mobility: 1.0,
            rat_ele: 40.0,
            race_w: 25.0,
            race_max_mat: 3200.0,
            pst_phase_max: 1.25,
            trap_danger_near: 2.0,
            trap_danger_safe: 1.0,
            material_scale: 10.0,
            adv_spread: 14.0,
            max_den_dist: 16.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_list_covers_exactly_the_struct() {
        // Every field is an f64, so the struct's size counts its fields.
        let fields = std::mem::size_of::<Weights>() / std::mem::size_of::<f64>();
        assert_eq!(fields, Weights::NAMES.len());
        let mut seen = std::collections::HashSet::new();
        for name in Weights::NAMES {
            assert!(seen.insert(*name), "duplicate weight name {name}");
        }
    }

    #[test]
    fn every_weight_can_be_read_and_set_by_name() {
        let mut weights = Weights::default();
        for name in Weights::NAMES {
            let before = weights.get(name);
            assert!(weights.set(name, before + 7.0), "{name} is settable");
            assert_eq!(weights.get(name), before + 7.0);
        }
        assert_ne!(weights, Weights::default());
    }

    #[test]
    fn setting_one_weight_leaves_the_others_alone() {
        let mut weights = Weights::default();
        assert!(weights.set("den_threat", 99.0));
        for name in Weights::NAMES {
            let expected = if *name == "den_threat" {
                99.0
            } else {
                Weights::default().get(name)
            };
            assert_eq!(weights.get(name), expected, "{name}");
        }
        assert_eq!(weights.den_threat, 99.0);
    }

    #[test]
    fn unknown_names_change_nothing() {
        let mut weights = Weights::default();
        assert!(!weights.set("den_threats", 1.0));
        assert!(!weights.set("", 1.0));
        assert_eq!(weights.get("den_threats"), 0.0);
        assert_eq!(weights, Weights::default());
    }

    #[test]
    fn the_defaults_are_finite() {
        for name in Weights::NAMES {
            assert!(Weights::default().get(name).is_finite(), "{name}");
        }
    }
}
