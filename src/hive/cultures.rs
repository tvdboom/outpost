use serde::{Deserialize, Serialize};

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
                "Double the next hatch. The extra creature follows its wave orders and only fights tonight."
            }
        }
    }

    /// Resin and Essence, paid on activation.
    pub(crate) const fn cost(self) -> [u32; 2] {
        match self {
            Self::Bloom => [4, 2],
            Self::Molt => [2, 1],
            Self::Acid => [3, 2],
            Self::Rebirth => [5, 3],
            Self::Pact => [3, 1],
            Self::Echo => [6, 3],
        }
    }

    pub(crate) const fn uses_remains(self) -> bool {
        matches!(self, Self::Bloom | Self::Acid | Self::Rebirth)
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Cultures {
    known: Vec<Culture>,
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

    pub(super) fn prepare_culture(&mut self, slot: usize, culture: Culture) -> bool {
        if !self.researched(Evolution::FermentationChamber)
            || !self.cultures.knows(culture)
            || self.cultures.prepared.contains(&culture)
        {
            return false;
        }
        let Some(current) = self.cultures.prepared.get_mut(slot) else {
            return false;
        };
        *current = culture;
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
