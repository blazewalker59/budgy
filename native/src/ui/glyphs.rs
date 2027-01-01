//! An icon for every Category, chosen by its name: the same one in every list and on every button. One whose name says
//! nothing known gets the plain tag.

use rune::{Color, Icon};

use super::icons::*;
use super::theme::Theme;
use crate::model::Tag;
use crate::state::State;

/// The first that fits is it, so the particular come before the general. `*` ends a word's start.
static BY_WORD: &[(&Icon, &[&str])] = &[
    (&ROLLER, &["upkeep", "repair*", "maintenance", "renovat*", "remodel*", "improvement*", "hardware", "furni*", "decor*"]),
    (&LEAF, &["garden*", "lawn", "yard", "plant*", "landscap*"]),
    (&SHIELD, &["insur*"]),
    (&BASKET, &["grocer*", "supermarket*", "food"]),
    (&CUP, &["coffee", "cafe*", "tea", "breakfast"]),
    (&FORK, &["dining", "restaurant*", "eating", "takeout", "takeaway", "lunch*", "dinner*", "meal*", "delivery"]),
    (&GLASS, &["drink*", "bar", "bars", "alcohol", "wine", "beer", "liquor"]),
    (&PAW, &["pet*", "dog*", "cat", "cats", "vet", "vets", "veterinar*"]),
    (&BOOK, &["educat*", "school*", "tuition", "college", "book*", "class", "classes", "course*", "student*"]),
    (&FACE, &["kid*", "child*", "baby", "babies", "daycare", "toy*", "family"]),
    (&DUMBBELL, &["fitness", "gym*", "sport*", "workout*", "exercise"]),
    (&HEALTH, &["health*", "medic*", "doctor*", "dent*", "pharmac*", "therap*", "vision", "hospital*"]),
    (&SCISSORS, &["beauty", "hair*", "salon*", "barber*", "cosmetic*", "grooming", "spa"]),
    (&SHIRT, &["cloth*", "apparel", "shoe*", "laundry"]),
    (&SUITCASE, &["travel*", "vacation*", "trip*", "holiday*", "hotel*", "flight*", "airfare"]),
    (&CAR, &["auto*", "car", "cars", "transport*", "transit", "gas", "fuel", "parking", "vehicle*", "commut*", "toll*", "uber", "taxi*", "bus", "train*"]),
    (&REPEAT, &["subscription*", "streaming", "membership*", "software", "app", "apps"]),
    (&BOLT, &["utilit*", "electric*", "power", "energy", "water", "heat*", "sewer"]),
    (&PHONE, &["phone*", "mobile", "internet", "cell*", "wifi", "cable"]),
    (&TICKET, &["entertain*", "fun", "movie*", "concert*", "event*", "game*", "hobb*", "music", "leisure", "recreation"]),
    (&GIFT, &["gift*", "present*", "birthday*", "christmas"]),
    (&HEART, &["tith*", "charit*", "donat*", "giving", "church", "love", "wedding*"]),
    (&CASH, &["cash", "check*", "atm", "withdraw*", "allowance*"]),
    (&BANK, &["bank*", "fee*", "saving*", "invest*", "loan*", "debt*", "interest", "retire*"]),
    (&BILL, &["bill*", "tax*", "legal", "professional", "office", "business", "work", "postage"]),
    (&BOX, &["big", "large", "major", "electronic*", "one-off*"]),
    (&PERSON, &["personal*", "self", "pocket"]),
    (&HOUSE, &["mortgage*", "rent", "hous*", "home*", "hoa", "clean*"]),
    (&BAG, &["shop*", "retail", "store*", "purchase*", "amazon", "stuff"]),
];

pub fn of(name: &str) -> &'static Icon {
    let name = name.to_lowercase();
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).collect();
    let fits = |k: &&str| match k.strip_suffix('*') {
        Some(start) => words.iter().any(|w| w.starts_with(start)),
        None => words.contains(k),
    };
    BY_WORD.iter().find(|(_, keys)| keys.iter().any(fits)).map_or(&TAG, |(icon, _)| icon)
}

/// Its icon, in its Tag's colour.
pub fn mark(s: &State, name: &str, t: &Theme) -> (&'static Icon, Color) {
    (of(name), t.tag(tag(s, name).unwrap_or(Tag::Nice)))
}

/// A purchase's: its Category's icon, in its own Tag's colour. Its Store's rule can make that another than the Category's.
pub fn bought(p: &crate::model::Purchase, t: &Theme) -> (&'static Icon, Color) {
    (of(&p.category), t.tag(p.tag))
}

/// Its Tag; none for what isn't one of the Household's Categories.
pub fn tag(s: &State, name: &str) -> Option<Tag> {
    s.choices.iter().find(|c| c.name == name && name != crate::demo::UNSORTED).map(|c| c.tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_category_gets_one_that_fits() {
        let is = |name: &str, icon: &Icon| assert_eq!(of(name).name, icon.name, "{name}");
        for (name, icon) in [
            ("Groceries", &BASKET),
            ("Drinks & dining", &FORK),
            ("Home upkeep", &ROLLER),
            ("Household", &HOUSE),
            ("Mortgage", &HOUSE),
            ("Childcare & education", &BOOK),
            ("Kids", &FACE),
            ("Healthcare", &HEALTH),
            ("Pets", &PAW),
            ("Auto & transport", &CAR),
            ("Personal care", &PERSON),
            ("Checks & cash", &CASH),
            ("Big Purchases", &BOX),
            ("Utilities & phones", &BOLT),
            ("TRAVEL & VACATION", &SUITCASE),
            ("Other", &TAG),
            ("Zzyzx", &TAG),
            ("", &TAG),
        ] {
            is(name, icon);
        }
        // The Categories a Household starts with are told apart by more than the plain tag.
        let plain: Vec<String> = State::demo().choices.iter().map(|c| c.name.clone()).filter(|n| of(n).name == TAG.name && n != "Other" && n != crate::demo::UNSORTED).collect();
        assert!(plain.is_empty(), "{plain:?}");
    }
}
