use serde::{Deserialize, Deserializer, Serialize, de};

use super::{Evolution, Hive};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Culture {
    Bloom,
    Molt,
    Acid,
    Rebirth,
    Pact,
    Echo,
    Rush,
}

impl Culture {
    pub(crate) const ALL: [Self; 7] = [
        Self::Bloom,
        Self::Molt,
        Self::Acid,
        Self::Rebirth,
        Self::Pact,
        Self::Echo,
        Self::Rush,
    ];
    pub(crate) const UNLOCK_COST: u32 = 6;

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Bloom => "Corpse bloom",
            Self::Molt => "Molt",
            Self::Acid => "Acid burst",
            Self::Rebirth => "Rebirth",
            Self::Pact => "Blood pact",
            Self::Echo => "Echo hatch",
            Self::Rush => "Spore rush",
        }
    }

    pub(crate) const fn description(self) -> &'static str {
        match self {
            Self::Bloom => {
                "Trigger all remains. Blue mist shields nearby brood for 5s. At 3s amber spores hatch a gnawer (two from Armor). At 7s green spores strike nearby walls or fences."
            }
            Self::Molt => "Heal active brood by 25% of maximum health and clear burning and slows.",
            Self::Acid => {
                "Dissolve remains within 10 m of a wall or fence for 45 damage each, even when fresh. Other remains stay intact."
            }
            Self::Rebirth => {
                "Consume the fallen brood with the highest breeding cost. It returns where it died with half health."
            }
            Self::Pact => "Active brood give up 15% of current health to hit 50% harder for 5s.",
            Self::Echo => {
                "Double the next hatch. The extra brood follow the same wave orders and only fight tonight."
            }
            Self::Rush => "Active brood move 40% faster for 5s.",
        }
    }

    /// Resin and Essence, paid on activation.
    pub(crate) const fn cost(self) -> [u32; 2] {
        match self {
            Self::Bloom => [8, 4],
            Self::Molt => [4, 2],
            Self::Acid => [6, 4],
            Self::Rebirth => [10, 6],
            Self::Pact => [6, 2],
            Self::Echo => [12, 6],
            Self::Rush => [5, 3],
        }
    }

    pub(crate) const fn uses_remains(self) -> bool {
        matches!(self, Self::Bloom | Self::Acid | Self::Rebirth)
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Cultures {
    known: Vec<Culture>,
    #[serde(deserialize_with = "deserialize_prepared")]
    pub(crate) prepared: [Culture; 2],
    spent: Vec<Culture>,
    pub(crate) echo: bool,
}

impl Default for Cultures {
    fn default() -> Self {
        let prepared = [Culture::Bloom, Culture::Molt];
        Self {
            known: prepared.to_vec(),
            prepared,
            spent: Vec::new(),
            echo: false,
        }
    }
}

impl Cultures {
    pub(crate) fn knows(&self, culture: Culture) -> bool {
        self.known.contains(&culture)
    }

    pub(crate) fn spent(&self, culture: Culture) -> bool {
        self.spent.contains(&culture)
    }

    pub(super) fn unlock_all(&mut self) {
        self.known = Culture::ALL.to_vec();
    }

    pub(super) fn reset_night(&mut self) {
        self.spent.clear();
        self.echo = false;
    }
}

// Restore missing choices in saves made when fewer than two cultures could be prepared.
fn deserialize_prepared<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<[Culture; 2], D::Error> {
    struct Prepared;

    impl<'de> de::Visitor<'de> for Prepared {
        type Value = [Culture; 2];

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("up to two distinct prepared cultures")
        }

        fn visit_seq<A: de::SeqAccess<'de>>(self, mut entries: A) -> Result<Self::Value, A::Error> {
            let mut prepared = Vec::new();
            while let Some(culture) = entries.next_element()? {
                if prepared.len() == 2 || prepared.contains(&culture) {
                    return Err(de::Error::custom("Invalid prepared cultures"));
                }
                prepared.push(culture);
            }
            Ok(match prepared.as_slice() {
                [] => [Culture::Bloom, Culture::Molt],
                [Culture::Bloom] => [Culture::Molt, Culture::Bloom],
                [culture] => [Culture::Bloom, *culture],
                [first, second] => [*first, *second],
                _ => unreachable!(),
            })
        }
    }

    deserializer.deserialize_tuple(2, Prepared)
}

impl Hive {
    pub(super) fn unlock_culture(&mut self, culture: Culture) -> bool {
        if !self.researched(Evolution::FermentationChamber)
            || self.cultures.knows(culture)
            || self.essence() < Culture::UNLOCK_COST
        {
            return false;
        }
        self.resources[2] -= Culture::UNLOCK_COST;
        self.cultures.known.push(culture);
        true
    }

    pub(super) fn set_culture_selection(&mut self, culture: Culture, selected: bool) -> bool {
        if !selected
            || !self.researched(Evolution::FermentationChamber)
            || !self.cultures.knows(culture)
            || self.cultures.prepared.contains(&culture)
        {
            return false;
        }
        self.cultures.prepared = [self.cultures.prepared[1], culture];
        true
    }

    pub(crate) fn can_pay_culture(&self, culture: Culture) -> bool {
        let [resin, essence] = culture.cost();
        self.resources[1] >= resin && self.essence() >= essence
    }

    pub(crate) fn spend_culture(&mut self, culture: Culture) -> bool {
        if !self.researched(Evolution::FermentationChamber)
            || !self.cultures.knows(culture)
            || !self.cultures.prepared.contains(&culture)
            || self.cultures.spent(culture)
            || !self.can_pay_culture(culture)
        {
            return false;
        }
        let [resin, essence] = culture.cost();
        self.resources[1] -= resin;
        self.resources[2] -= essence;
        self.cultures.spent.push(culture);
        true
    }
}

#[test]
fn culture_selections_round_trip_in_old_and_current_save_formats() {
    for (saved, expected) in [
        ("(Molt,Bloom)", [Culture::Molt, Culture::Bloom]),
        ("(Acid,Bloom)", [Culture::Acid, Culture::Bloom]),
        ("(Bloom,)", [Culture::Molt, Culture::Bloom]),
        ("(Acid,)", [Culture::Bloom, Culture::Acid]),
        ("()", [Culture::Bloom, Culture::Molt]),
    ] {
        let cultures: Cultures = ron::from_str(&format!(
            "(known:[Bloom,Molt,Acid],prepared:{saved},spent:[],echo:false)"
        ))
        .unwrap();
        assert_eq!(cultures.prepared, expected);
        let ron = ron::to_string(&cultures).unwrap();
        let restored: Cultures = ron::from_str(&ron).unwrap();
        assert_eq!(restored.prepared, cultures.prepared);

        let mut bytes = Vec::new();
        ciborium::into_writer(&cultures, &mut bytes).unwrap();
        let restored: Cultures = ciborium::from_reader(bytes.as_slice()).unwrap();
        assert_eq!(restored.prepared, cultures.prepared);
    }

    #[derive(Serialize)]
    struct LegacyCultures {
        known: [Culture; 3],
        prepared: Vec<Culture>,
        spent: Vec<Culture>,
        echo: bool,
    }
    for (prepared, expected) in [
        (vec![Culture::Acid], [Culture::Bloom, Culture::Acid]),
        (vec![], [Culture::Bloom, Culture::Molt]),
    ] {
        let legacy = LegacyCultures {
            known: [Culture::Bloom, Culture::Molt, Culture::Acid],
            prepared,
            spent: Vec::new(),
            echo: false,
        };
        let mut bytes = Vec::new();
        ciborium::into_writer(&legacy, &mut bytes).unwrap();
        let restored: Cultures = ciborium::from_reader(bytes.as_slice()).unwrap();
        assert_eq!(restored.prepared, expected);
    }
}
