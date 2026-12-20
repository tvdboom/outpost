use serde::{Deserialize, Deserializer, Serialize, Serializer, de, ser::SerializeTuple};

use super::{Evolution, Hive};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Culture {
    Bloom,
    Molt,
    Acid,
    Rebirth,
    Pact,
    Echo,
}

impl Culture {
    pub(crate) const ALL: [Self; 6] = [
        Self::Bloom,
        Self::Molt,
        Self::Acid,
        Self::Rebirth,
        Self::Pact,
        Self::Echo,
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
        }
    }

    pub(crate) const fn uses_remains(self) -> bool {
        matches!(self, Self::Bloom | Self::Acid | Self::Rebirth)
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Cultures {
    known: Vec<Culture>,
    #[serde(
        serialize_with = "serialize_prepared",
        deserialize_with = "deserialize_prepared"
    )]
    pub(crate) prepared: Vec<Culture>,
    spent: Vec<Culture>,
    pub(crate) echo: bool,
}

impl Default for Cultures {
    fn default() -> Self {
        let prepared = vec![Culture::Bloom, Culture::Molt];
        Self {
            known: prepared.clone(),
            prepared,
            spent: Vec::new(),
            echo: false,
        }
    }
}

impl Cultures {
    pub(crate) const MAX_PREPARED: usize = 2;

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

// Old saves wrote a fixed two-culture tuple. Keep that format while allowing fewer choices.
fn serialize_prepared<S: Serializer>(
    prepared: &[Culture],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let mut tuple = serializer.serialize_tuple(prepared.len())?;
    for culture in prepared {
        tuple.serialize_element(culture)?;
    }
    tuple.end()
}

fn deserialize_prepared<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<Culture>, D::Error> {
    struct Prepared;

    impl<'de> de::Visitor<'de> for Prepared {
        type Value = Vec<Culture>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("up to two distinct prepared cultures")
        }

        fn visit_seq<A: de::SeqAccess<'de>>(self, mut entries: A) -> Result<Self::Value, A::Error> {
            let mut prepared = Vec::new();
            while let Some(culture) = entries.next_element()? {
                if prepared.len() == Cultures::MAX_PREPARED || prepared.contains(&culture) {
                    return Err(de::Error::custom("Invalid prepared cultures"));
                }
                prepared.push(culture);
            }
            Ok(prepared)
        }
    }

    deserializer.deserialize_tuple(Cultures::MAX_PREPARED, Prepared)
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
        if !self.researched(Evolution::FermentationChamber) || !self.cultures.knows(culture) {
            return false;
        }
        let prepared = &mut self.cultures.prepared;
        let index = prepared.iter().position(|&entry| entry == culture);
        match (selected, index) {
            (false, Some(index)) => {
                prepared.remove(index);
            }
            (true, None) => {
                if prepared.len() == Cultures::MAX_PREPARED {
                    prepared.remove(0);
                }
                prepared.push(culture);
            }
            _ => return false,
        }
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
    let mut cultures: Cultures =
        ron::from_str("(known:[Bloom,Molt],prepared:(Molt,Bloom),spent:[],echo:false)").unwrap();
    assert_eq!(cultures.prepared, [Culture::Molt, Culture::Bloom]);

    while !cultures.prepared.is_empty() {
        cultures.prepared.pop();
        let ron = ron::to_string(&cultures).unwrap();
        let restored: Cultures = ron::from_str(&ron).unwrap();
        assert_eq!(restored.prepared, cultures.prepared);

        let mut bytes = Vec::new();
        ciborium::into_writer(&cultures, &mut bytes).unwrap();
        let restored: Cultures = ciborium::from_reader(bytes.as_slice()).unwrap();
        assert_eq!(restored.prepared, cultures.prepared);
    }
}
