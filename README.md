<div align="center">

# Outpost
### An asymmetric siege game for browser and desktop

<br><br>
[![Play](https://gist.githubusercontent.com/cxmeel/0dbc95191f239b631c3874f4ccf114e2/raw/play.svg)](https://tvdboom.itch.io/outpost)
<br><br>
</div>

<img src="scenery/outpost-preparation.png" alt="The fortified Day 18 Outpost with stone walls, a water moat, field emplacements, traps, and a salvage convoy leaving the gate">
<img src="scenery/outpost-engineering.png" alt="The Day 18 Engineering depot offering land mines, pits, fire traps, shock traps, and three kinds of field barriers">
<img src="scenery/outpost-night-defense.png" alt="The Night 18 siege with searchlights illuminating attacking brood, flamethrowers firing, and the perimeter under attack">
<img src="scenery/hive-colony.png" alt="The mature Day 15 Hive colony with a large queen, foragers carrying resources, eggs, and brood roaming the cavern">
<img src="scenery/hive-assault-planning.png" alt="The Day 15 Assault tunnels with 79 brood assigned across three attack waves and advanced formation and tactic settings">
<img src="scenery/hive-night-assault.png" alt="The Night 15 Hive assault with armored brood breaking through the Outpost, webs ensnaring defenders, and Corpse bloom shielding the attackers">

<br>

## 📜 Overview

Outpost is an asymmetric siege game set at a woodland fort. Play as the survivors or command the
Hive that surrounds them. Each side prepares during the day and fights over the same outpost at
night.

### Win conditions

- **Outpost** Keep at least one fort patroller alive for as many nights as possible.
- **Hive** Break through the defenses and kill the last fort patroller to win.

### Day and night

By day, the Outpost assigns its workforce and builds defenses while the Hive forages and prepares
brood. At dusk, the brood emerge and attack the perimeter. The survivors repair, resupply, and
prepare again at dawn.

There is no night limit. The campaign continues until the Hive wins and the Outpost falls.
Both results screens show the final night's damage. **Spectate** lets you inspect the battlefield.
In solo play, **Retry** restores the day just before that night began, including your preparations.
**Replay** starts a fresh campaign on the same side before Night 1.

<br>

## 🎮 Gameplay

### Single player and LAN

On itch.io, select **Run game** and the main menu opens automatically after loading.
To start a solo game, select **New Game** in the browser or **Single Player** on desktop.
Choose **Outpost** or **Hive**, then select **Begin Night** when your preparations are complete.
The computer plays the opposing faction. You can save, pause, and change combat speed in solo
games. The browser version supports solo play on computers, phones, and tablets.

In solo Outpost, each Armorer produces 43 ammo, each Scout produces 8 fuel, and each
Engineer produces 26 scrap at dawn before research bonuses. The Hive hatches near the defenses
and across the clearing. As nights advance, more low-level brood join the heavier units.

1. For LAN play, both players open the desktop version and select **Multiplayer**.
2. One player selects **Host Game**. The other enters the address shown in the host's lobby and
   selects **Join Game**. The default port is TCP 27471.
3. Each player selects a faction. The host selects **Start Game** once both slots are filled.
4. Select **Ready for Night** when your preparations are complete. Changing your preparations
   clears your readiness. Night starts as soon as both players are ready.

In LAN games the host runs combat at 1× and streams the live battlefield to the other player.
If the connection drops, either player can continue locally and save the game. Reconnecting to the
same match restores the host's current battlefield. Select **Save Game** from the game menu during
preparation or combat. Loading a multiplayer save opens a new host lobby with the saved faction
selected, ready for the other player to join and continue.

### Defending the Outpost

#### Prepare during the day

- **Shelter.** Assign Researchers, Engineers, Armorers, and Scouts to produce research points,
  scrap, ammo, and fuel at dawn. Everyone else serves as a soldier. The outpost reserves two
  soldiers per guard tower and at least one to patrol the fort.
- **Research workshop.** Spend research points and scrap on the **Weapons** and **Utility** trees.
  Scroll sideways to see later projects. Research **Cannon** to open **Explosive ordnance**, which
  leads to **Bazookas** and **Blast engineering**. **Blast engineering** unlocks **Mortar**, which
  leads to **Missile launcher**. In Utility, **Workshop methods** improves research output and
  opens upgrades for ammo, fuel, and scrap production. **Jeep** leads to **Route mapping** and
  then **Field recovery**, which improves expedition technology rewards. Utility also includes
  searchlights and survivor recruitment.
- **Engineering depot.** Open **Wall & Defenses** to repair damaged wall sections, reinforce the
  wall, or upgrade it from wood to metal and then stone. Build or upgrade the outer fence,
  electrify it, or dig a water moat to slow attackers. In **Traps & Barriers**, choose a trap and
  place it on visible, dry ground clear of other defenses. Inspect placed traps during the day to
  see their effects or sell them for half their scrap cost.
- **Traps.** Land mines detonate once, dealing up to 2,400 base damage to nearby ground enemies.
  Pits deal 28 damage and slow each ground enemy for 4.5 seconds on first contact. Each pit
  has 30 points and can catch several enemies at once without rearming. Tiny enemies use
  1 point each, small enemies use 2 and medium enemies use 3. Large and huge enemies walk
  over pits, as do enemies that need more points than the pit has left.
  Fire traps cost 24 fuel for 12 uses and burn the ground for 6 seconds. Shock traps cost
  20 fuel for 20 uses and damage and slow groups. Both rearm between uses and cost fuel
  when placed. Traps carry their remaining capacity into the next night.
  **Trap capacity** raises the limit from 20 to
  50. **Expanded trap capacity** raises it to 70.
- **Barriers.** In **Traps & Barriers**, choose wood, stone, or metal from the Barriers column.
  Click the start, move to preview the route and its cost, then click again to build. Routes turn
  in eight directions, join existing ends, and trim segments at trap edges so brood can cross
  through the opening. Right-click cancels. One trap slot covers up to two segments built together.
  Click a placed barrier on the map to sell it. Hover another barrier along the line to
  preview the range, click to lock it, then use **Sell** to collect the displayed scrap refund.
  **Metal barriers** unlocks metal lines and upgrades older standalone stakes. Research
  **Stone barriers** after **Metal barriers** to build stone lines. In the Hive’s **Orders** panel,
  **Detour** sends brood around short obstructions and
  **Break** tells them to attack barriers in their way.
- **Guard towers and searchlights.** Inspect the circular wall markers to build them. Guard towers
  inherit the wall material, extend night vision, and increase mounted weapon range when active.
  Each tower needs a crew of two soldiers, who fire farther from its platform. You can sell a
  tower during the day for half its build cost. **Searchlight design** unlocks searchlights and
  leads to **Guard towers**, which unlocks tower construction. Each wall has two marked positions,
  and each position holds one tower or light.
- **Weapon mounts.** You start with one machine gun per wall. Inspect a mount during the day to
  install or remove weapons. Inspect an installed weapon during the day or night to tune it and
  choose its targets. Machine guns, cannons, flamethrowers, and anti-air guns fit wall
  mounts. Artillery and turrets also fit camp emplacements, which are required for mortars and
  missile launchers. Research other weapons' blueprints before installing them. **Field
  emplacements**, unlocked after **Flamethrower**, adds two exterior mounts per side for machine
  guns, anti-air guns, or flamethrowers.
- **Armory.** Compare all eight weapons and upgrade them through level 5. Each level gives machine
  guns 4 damage and 45 range. Artillery gains 5% of its base damage, 140 range, and 10 percentage
  points of armor penetration. Anti-air guns gain damage and fire rate, and flamethrowers gain
  damage and flame radius. Cannons, mortars, and turrets gain 34% of base damage and 24 range.
  Turrets also gain 5% of their base firing rate per level. Mortars can fire up to 3, 4, 4, 5, or
  5 shells per salvo at levels 1 through 5. Missile launchers gain range and fire rate while
  keeping the same damage per rocket. Their salvo limits by level are 3, 4, 6, 8, and 10 rockets.
- **Expedition garage.** Send a road scout for 1–2 days, a salvage convoy for 2–3 days, or deep
  recon for 3–4 days. Each trip uses available patrol soldiers. Road scouts need 18 ammo and
  36 fuel, convoys need 45 ammo and 80 fuel, and deep recon needs 95 ammo and 180 fuel.
  **Route mapping** saves 25% of the fuel. Crews can return with resources, technology,
  recruits, or casualties, and they can go missing. Only one crew can be away at a time. Research
  **Jeep** to cut a day off every trip, to a minimum of one day.
  Returning crews arrive at dawn once the wave is clear.

#### Manage the siege

- **Match weapons to the brood.** Use mortars and missile launchers against dense ground
  swarms. Their blasts have low armor penetration and deal reduced damage to some stronger brood.
  Use artillery and turrets against armored brood. The anti-air gun defaults to **Airborne** for 1.8×
  base damage against flyers. Turrets deal 30% damage to flyers.
  **Ground** targets ground brood only and **All** engages both. Shots against ground brood deal
  55% of base damage at 65% range. At level 5, the three modes fire 7, 5, and 4 shots per second,
  respectively. The other mounted weapons target ground brood.
- **Manage ammo and fuel.** Use the battle panel to change settings for every installed weapon of
  a type or buy emergency ammo or fuel with scrap.
  Select **Hold fire** to pause a weapon and keep its slider setting. Choose a target to resume.
  A soldier's rifle fires once per second for 1 ammo and 21 base damage. Ammo costs start
  at 1 for the first 23 damage. Divide the remaining base damage by 46 and round up to find
  the extra ammo per shot. At the same settings, upgrades keep the cost per shot unchanged.
  A faster weapon can still use more ammo per second.
  A machine gun deals 24 damage at level 1. Its settings from 1 to 5 shots per second cost
  2, 3, 4, 5, and 6 ammo per shot. At the default 2 shots per second it spends 6 ammo per second.
  Artillery costs 4, 5, or 6 ammo per shot at 1, 2, or 3 shots per second. Longer cannon range
  costs more ammo and reduces accuracy. Anti-air guns use 2–5 ammo per shot depending on
  the target mode and firing speed slider position. Turrets also spend more ammo per shot
  at faster settings. The Armory shows the full cost range for each weapon.
  Flamethrowers use 2, 3, 4, 6, or 8 fuel per burst at 1×, 1.5×, 2×, 2.5×, or 3× range.
- **Set targets and salvos.** Turrets can target **Closest**, **Strongest** by maximum health,
  or **Density** to favor groups. Mortars and missile launchers fire their salvos simultaneously
  from separate tubes, up to the selected salvo size and available ammo. Mortars target enemies
  within 30° on either side of the main target's direction. Missile launchers can engage targets
  in any direction. Both can cover a tight group of smaller enemies with one blast. They can
  focus up to three projectiles on a Large enemy or up to five on a Huge enemy in one salvo,
  based on how many hits the target is expected to need. Mortars start at 4 ammo per shell and
  missile launchers at 5 ammo per missile. Each step above a one-shot salvo adds one ammo to the
  cost of each projectile fired. Unlocking a larger salvo costs no extra ammo until you select it.
- **Control traps and visibility.** Set the minimum enemy size for mines, fire traps, and shock
  traps when placing them or in the battle panel. **Small** is the default. Choose **Medium** or
  **Large** to save charges for bigger brood, or **Never** to keep every trap of that type
  inactive. Inspect visible enemies to check their size, live health, stats, and counters.
  Searchlights use fuel to reveal brood beyond normal night vision and slow them by 8%. Weapons
  can fire on revealed brood within range.
- **Watch for breaches.** Wall sections take damage independently. Fort patrollers move to threatened
  sections as brood approach and cover gaps once they open. Tower crews stay at their posts.
  Without enough ammo to fire, patrollers draw knives and close in on brood inside the fort.
  Each strike deals just 1 damage before armor. Resupply to get soldiers shooting again.
  If the last patroller falls, the Hive wins even if tower crews survive. Injured soldiers show health
  bars, and casualties reduce the population. **Bazookas** equips one launcher for every four
  soldiers, rounded up. Each rocket spends three ammo and damages nearby brood. **Marines**
  follows **Bazookas** and gives all soldiers 150 health and 50% more damage with either weapon.

At dawn, use the **Night Report** to see how much damage each weapon or trap dealt and which brood
you faced. Use it to decide what to repair, resupply, or upgrade before the next night.
In solo Outpost, the Hive prepares two cultures from Night 4 onward. The report lists the cultures
it activated during the fight.

### Commanding the Hive

#### Grow the colony

- **Queen’s chamber.** Assign workers to forage for Biomass, Resin, or Essence, or to
  sample the pools. All other workers automatically attend the queen and grow the colony
  at dawn. Each worker sampling the pools produces 2 Evolution Points the next day,
  or 3 with **Pool Sampling**.
- **Scavenger tunnels.** Send 2, 4, or 6 workers on one of three missions.
  Each route lists its Biomass and Resin costs, nights away, risks, and possible haul.
  Each longer route triples the resource costs and quadruples the supply haul. Returning crews
  recover supplies and can also discover one Evolution project with met prerequisites.
  Surviving workers return to the Queen's chamber. **Scent Trails** shortens trips by
  one night, to a minimum of one. **Safe Passage** lets you spend an extra night to
  prevent the whole crew from going missing. Individual workers can still die.
  **Guided Search** lets you pick a project before dispatch. The chance of discovery
  stays the same. If you finish that project first, the crew can discover another one.
- **Evolution chamber.** Spend Evolution Points and Essence in **Colony** to discover and
  improve swarm, flying, and armored brood. In **Utility**, **Pool Sampling** leads to upgrades
  for Biomass, Resin, and Essence foraging. Each upgrade adds 6 Biomass, 2 Resin, or
  2 Essence per matching forager. Separate branches unlock scavenging options and
  increase daily breeding capacity. Use the mouse wheel to move sideways through each tree.
- **Culture chamber.** In **Utility**, research **Pool Sampling**, **Essence Foraging**,
  then **Culture Chamber** to unlock seven night cultures south of the queen.
  The chamber starts with **Corpse bloom** and **Molt**
  prepared. Unlock another culture of your choice for 6 Essence. Keep two cultures prepared
  for the night. Selecting another culture replaces your oldest selection. Your choices carry
  over until you change them. All brood are infected
  automatically. Each ability can be used once per night and costs Resin and Essence
  only when activated. Keep enough supplies after buying brood and research.
- **Hatchery.** Browse all brood and filter by Swarm, Air, or Armor. Use + to buy one
  creature and − to refund one bought that day. Hold Shift to buy or refund up to five at
  once. Every creature uses Biomass and daily breeding capacity. Air, armored, and stronger
  Swarm brood also cost Resin. New brood go to the tunnel with the least breeding
  capacity assigned. The entire army hatches at full health each night, including
  brood lost during previous attacks. Unused breeding capacity expires at dusk.
- **Assault tunnels.** The insect icon shows the number of creatures across all waves.
  The breeding capacity icon shows the sum of their breeding costs. A Bark ripper
  counts as 1 and a Crown tarantula counts as 15. The Hatchery's daily allowance is
  separate. Drag a number under Opening, Main, or Reserve to move whole
  creatures between waves, or click it to type a count. Each wave shows its assigned
  breeding capacity and its limit. With two or more creatures, leave at least one in a
  different wave. Opening can use up to half the total breeding capacity, rounded up.
  A lone creature can hatch in any wave.
- **Wave orders.** Select a wave to set its directions, formation, and tactic. Brood hatch
  gradually during that wave. For example, use the starting **Skirmish line** and **Rush**
  to help Swarm brood survive and reach the wall early in Opening. In Main attack, send
  Armor brood through the same gap with **Concentrated assault** and **Harden** for extra
  damage and protection. Save fast flyers for a late Reserve on a different side.
  In **Formations & Tactics** (**Orders** on small screens), spend 6 Essence to discover
  a random new order in the column you choose.
  There are eight formations and eight tactics. In **Deployment** (**Deploy** on narrow
  screens), pair any unlocked formation and tactic for free. Each wave keeps its orders
  until you change or reset them.
  After the first night, use **Last night** (the moon icon) to restore the previous
  night’s wave assignments, directions, formations, and tactics. **Reset** restores
  the defaults. Both keep today’s brood and all discoveries.
- **Hive memory.** Each side earns up to 4% extra damage per night. The game adds up the
  breeding costs of the brood that hatched from each side across all waves, multiplies
  each side's share by 4%, and rounds up. An even split between North and East earns
  2% on each. Repeating a formation or tactic in the same wave adds
  2% each for all brood in that wave. Changing Opening's tactic leaves Main attack's
  bonuses intact. Direction, formation, and tactic bonuses stack up to 16%, 8%, and 8%
  respectively, for a maximum of **32% extra damage per hit**. Skipping a side resets its
  bonus. An empty wave loses both order bonuses at dawn.

#### Attack the outpost

- **Watch the reinforced side.** The solo Outpost shifts defenses toward the side with the
  highest memory bonus. After three nights attacking only from North, another northern attack
  gets +12% from that side. Switching to South avoids the buildup and keeps any repeated
  tactics. **Deployment** previews each wave’s bonuses for tonight.
  In LAN games, the Outpost player can check **Enemies** for bonuses the Hive has earned.
- **Pick brood for the defenses.** Undermaws tunnel under moats and outer fences. Gravecoils
  tunnel under moats and attack outer fences. Large brood step over outer fences, stakes, and
  metal barriers. The fort wall still stops ground attackers. Ditchvaults leap over moats and
  stakes. Bile drinkers spit venom, and mortarbacks lob acid from farther away. Hatchmothers
  carry six grit gnawers that spill out when they die. War chanters and some stronger brood speed
  up nearby brood, and crown tarantulas also improve their protection and damage.
- **Build around specialist brood.** Iron bastions unfold a shell over up to four ground brood
  from their wave and approach. The escorts match the bastion's pace and are safe from frontal
  blasts. Undermaws lead up to three light brood through a tunnel, and mortarbacks coat the
  barriers they hit so melee brood deal more damage to them.
- **Time your airborne attack.** Pike darters bank to evade incoming shots. Cinder lances
  slow watchtower crews with needle volleys. Ash shrouds shed scales to shorten a searchlight
  beam and release three cinder lances over the wall, or scatter them injured if shot down early.
- **Use your two orders.** Brood hatch automatically. The battle panel highlights Opening
  at dusk, Main attack at 10 seconds, and Reserve at 20 seconds. Choose a direction to
  redirect all unhatched brood in the current wave, or use **Release wave** to hatch them
  together. **Rally** speeds up the swarm for five seconds. Each action spends one order.
- **Trigger a culture.** Open the battle panel with **B** or the ant button on touch
  screens. Your selected cultures preview their effects and costs. Using them leaves
  your night orders available. Each fallen creature leaves spores for 12 seconds.
  Consuming remains spends them for both abilities. Newly fallen brood can still feed
  your other culture.

| Night culture | Resin | Essence | Effect |
|---|---:|---:|---|
| Corpse bloom | 8 | 4 | Trigger every remaining spore at once. Blue spores cut damage taken by brood within 12 m by 28% for 5 seconds. At 3 seconds, amber spores hatch a grit gnawer, or two from Armor. From 7 seconds, spores within 10 m of a wall or fence turn green and strike it for 45 base damage instead. |
| Molt | 4 | 2 | Active brood recover 25% of maximum health and shed burns and slows. |
| Acid burst | 6 | 4 | Each casualty within 10 m of a wall or fence deals 45 base damage to it, even when fresh. More distant spores remain available. |
| Rebirth | 10 | 6 | The fallen creature with the highest breeding cost returns at half health where it died. |
| Blood pact | 6 | 2 | Active brood trade 15% of current health for 50% more damage per strike for 5 seconds. |
| Echo hatch | 12 | 6 | Duplicate whichever brood hatches next. Both hatch at the same approach. |
| Spore rush | 5 | 3 | Active brood move 40% faster for 5 seconds. |

Try sending a swarm into the fence during Opening. Wait for the first losses to turn
green, then trigger Bloom as the Main attack arrives. The oldest remains break down
the fence while fresh ones shield reinforcements. If the last attacker falls, you
have up to 4.5 seconds to use an available corpse ability before dawn.

Open the **Night Report** next to **Weapons** during the day to review each completed assault.
**Brood damage** lists losses, damage to structures, and soldiers killed by each brood type.
**Outpost damage** shows how much damage each weapon or trap type dealt to the brood. Switch
between totals and averages per weapon or trap. Scroll each list separately to compare them.

<br>

## ⌨️ Key Bindings

### Keyboard and mouse

| Input | Action |
| --- | --- |
| `W`, `A`, `S`, `D` or arrow keys | Pan the battlefield. |
| Mouse drag | Pan the battlefield. |
| Mouse wheel | Zoom around the cursor. |
| `Home` | Recenter the camera on the outpost. |
| Left click | Open a building or chamber panel, or place the selected trap. |
| Hover | Inspect an enemy, weapon mount, or fortification. |
| `Esc` | Go back from faction selection or multiplayer menus. In-game, exit placement, close a panel, or toggle the game menu. |
| `Enter` | Start a solo night or toggle LAN readiness. |
| `E` | Open **Enemies** as the Outpost or **Weapons** as the Hive. Both pause solo combat and close with `E`, `S`, or `Esc`. |
| `B` | Hide or show the night battle panel for either side. |
| `R` | Open or close the Night Report during the day or after the match ends. |
| `Space` | Pause or resume solo combat. The timer's pause button does the same. |
| `Ctrl` + `←` / `→` | Halve or double solo combat speed, from 0.25× to 8×. |
| `Ctrl` + `↑` | Apply the resource cheat. As the Hive, also gain three workers. |
| `Ctrl` + `Shift` + `↑` | As the Outpost, add 10,000 each of ammo, fuel, scrap, and research points, recruit two survivors, complete all Workshop research, and upgrade every Armory weapon to level 5. As the Hive, gain resources and three workers, unlock all evolutions, and add ten units of each brood type directly to the army. Advance one day for either side, with the advance applied at dawn during combat. |

### Touch controls

| Input | Action |
| --- | --- |
| Drag or pinch | Pan with one finger or zoom with two. |
| Tap | Open a building or chamber, inspect a mount or visible enemy, or place a selected trap. |
| **Recenter** | Return the camera to the outpost. |
| **Menu** | Open the in-game menu. |
| **Battle** | Open defenses and resupply for the Outpost or orders and cultures for the Hive. Includes pause and speed controls in solo play. |
| **Finish** | Exit placement mode. |
