<div align="center">

# Outpost
### An asymmetric siege game for browser and desktop

<br><br>
[![Play](https://gist.githubusercontent.com/cxmeel/0dbc95191f239b631c3874f4ccf114e2/raw/play.svg)](https://tvdboom.itch.io/outpost)
<br><br>
</div>

<img src="scenery/woodland-outpost.png" alt="The Day 14 outpost with stone walls, a moat, and weapons on the walls and in the field">
<img src="scenery/armory.png" alt="The Day 14 Armory showing level 5 weapon upgrades">
<img src="scenery/night-siege.png" alt="The Night 14 siege with searchlights, weapons firing on the Hive, and all eight weapon types listed in the battle panel">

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

<br>

## 🎮 Gameplay

### Single player and LAN

In solo play, select **Single Player**, choose **Outpost** or **Hive**, then select **Begin Night**
when your preparations are complete. The computer plays the opposing faction. You can save, pause,
and change combat speed in solo games. The browser version supports solo play on computers,
phones, and tablets.

In solo Outpost, each assigned Armorer produces 43 ammo and each assigned Engineer
produces 26 scrap at dawn before research bonuses. The Hive hatches near the defenses
and across the clearing. As nights advance, more low-level brood join the heavier units.

1. For LAN play, both players open the desktop version and select **Multiplayer**.
2. One player selects **Host Game**. The other enters the address shown in the host's lobby and
   selects **Join Game**. The default port is TCP 27471.
3. Each player selects a faction. The host selects **Start Game** once both slots are filled.
4. Select **Ready for Night** when your preparations are complete. Changing your preparations
   clears your readiness. Night starts as soon as both players are ready.

In LAN games the host runs combat at 1× and streams the live battlefield to the other player.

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
  Pits injure and slow one enemy (30 uses), fire traps leave a burn area for 6s (12 uses), and
  shock traps damage and slow groups (20 uses). Reusable traps rearm between uses, and traps
  carry their remaining uses into the next night. **Trap capacity** raises the limit from 20 to
  50. **Expanded trap capacity** raises it to 70.
- **Barriers.** In **Traps & Barriers**, choose wood, stone, or metal from the Barriers column.
  Click the start, move to preview the route and its cost, then click again to build. Routes turn
  in eight directions, join existing ends, and trim segments at trap edges so brood can cross
  through the opening. Right-click cancels. One trap slot covers up to two segments built together.
  Click a placed barrier on the map to sell it. Hover another barrier along the line to
  preview the range, click to lock it, then use **Sell** to collect the displayed scrap refund.
  **Metal barriers** unlocks metal lines and upgrades older standalone stakes. Research
  **Stone barriers** after **Metal barriers** to build stone lines. In **Hive orders**,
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
  recon for 3–4 days. Each trip uses available patrol soldiers. Each longer route triples the
  ammo and fuel costs and quadruples the supply haul. Crews can return with resources, technology,
  recruits, or casualties, and they can go missing. Only one crew can be away at a time. Research
  **Jeep** to cut a day off every trip, to a minimum of one day.
  Returning crews arrive at dawn once the wave is clear.

#### Manage the siege

- **Match weapons to the brood.** Use mortars and missile launchers against dense ground
  swarms. Their blasts have low armor penetration and deal reduced damage to bosses. Use
  artillery and turrets against armored brood. The anti-air gun defaults to **Airborne** for 1.8×
  base damage against flyers. Turrets deal 30% damage to flyers.
  **Ground** targets ground brood only and **All** engages both. Shots against ground brood deal
  55% of base damage at 65% range. At level 5, the three modes fire 7, 5, and 4 shots per second,
  respectively. The other mounted weapons target ground brood.
- **Manage ammo and fuel.** Use the battle panel to change settings for every installed weapon of
  a type or buy emergency ammo or fuel with scrap.
  Select **Hold fire** to pause a weapon and keep its slider setting. Choose a target to resume.
  Weapons spend supplies as they fire. At every upgrade level, a machine gun at 1 shot per second
  spends 1 ammo per shot. Settings from 2 to 5 shots per second spend 3, 6, 10, and 15 ammo per
  shot. Artillery spends 3, 5, or 8 ammo per shot at 1, 2, or 3 shots per second. Longer cannon
  range costs more ammo and reduces accuracy. Anti-air guns and turrets also spend more ammo per
  shot at faster settings. The Armory shows the cost ranges.
  Flamethrowers spend 1 fuel per burst at 1× range, 4 at 2×, and 8 at 3×.
- **Set targets and salvos.** Turrets can target **Closest**, **Strongest** by maximum health,
  or **Density** to favor groups. Mortars and missile launchers fire their salvos simultaneously
  from separate tubes, up to the selected salvo size and available ammo. Mortars target enemies
  within 30° on either side of the main target's direction. Missile launchers can engage targets
  in any direction. Both can cover a tight group of smaller enemies with one blast. They can
  focus up to three projectiles on a Large enemy or up to five on a Huge enemy in one salvo,
  based on how many hits the target is expected to need. Mortars start at 3 ammo per shell and
  missile launchers at 4 ammo per missile. Each step above a one-shot salvo adds one ammo to the
  cost of each projectile fired.
- **Control traps and visibility.** Set the minimum enemy size for mines, fire traps, and shock
  traps when placing them or in the battle panel. **Small** is the default. Choose **Medium** or
  **Large** to save charges for bigger brood, or **Never** to keep every trap of that type
  inactive. Inspect visible enemies to check their size, live health, stats, and counters.
  Searchlights use fuel to reveal brood beyond normal night vision and slow them by 8%. Weapons
  can fire on revealed brood within range.
- **Watch for breaches.** Wall sections take damage independently. Fort patrollers move to threatened
  sections as brood approach and cover gaps once they open. Tower crews stay at their posts.
  Without enough ammo to fire, patrollers close in and kick brood inside the fort. A kick deals
  just 1 damage before armor. Resupply to get soldiers shooting again.
  If the last patroller falls, the Hive wins even if tower crews survive. Injured soldiers show health
  bars, and casualties reduce the population. **Bazookas** equips one launcher for every four
  soldiers, rounded up. Each rocket spends three ammo and damages nearby brood. **Marines**
  follows **Bazookas** and gives all soldiers 150 health and 50% more damage with either weapon.

At dawn, use the **Night Report** to see how much damage each weapon type dealt and which brood
you faced. Use it to decide what to repair, resupply, or upgrade before the next night.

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
  Surviving workers return to the Queen's chamber.
- **Evolution chamber.** Spend Evolution Points and Essence in **Colony** to discover and
  improve swarm, flying, and armored brood. In **Utility**, **Pool Sampling** leads to upgrades
  for Biomass, Resin, and Essence foraging. Separate branches improve worker production and
  daily breeding capacity. Use the mouse wheel to move sideways through each tree.
  The **Fermentation chamber** converts Resin into Biomass once per day.
- **Hatchery.** Browse all brood and filter by Swarm, Air, or Armor. Use + to buy one
  creature and − to refund one bought that day. Hold Shift to buy or refund up to five at
  once. Every creature uses Biomass and daily breeding capacity. Air, armored, and stronger
  Swarm brood also cost Resin. New brood go to the
  least populated tunnel. The entire army hatches at full health each night, including
  brood lost during previous attacks. Unused breeding capacity expires each day.
- **Assault tunnels.** Use the sliders or type exact counts to assign brood to Opening, Main,
  and Reserve. Brood hatch gradually during their wave's time window from the directions you
  select. In **Tactics**, spend 6 Essence to discover a formation or wave ability. Each wave
  can use a formation and an ability together. Skirmish line is free, and clearing a prepared
  tactic or leaving its wave empty returns the preparation cost.
  Research Hatchery Tunnels to gain a third night order.

#### Attack the outpost

- **Pick brood for the defenses.** Undermaws tunnel under moats and outer fences. Gravecoils
  tunnel under moats and attack outer fences. Large brood step over outer fences, stakes, and
  metal barriers. The fort wall still stops ground attackers. Ditchvaults leap over moats and
  stakes. Bile drinkers spit venom, and mortarbacks lob acid from farther away. Hatchmothers
  carry six grit gnawers that spill out when they die. War chanters and bosses speed up nearby
  brood, and crown tarantulas also improve their protection and damage.
- **Build around specialist brood.** Iron bastions unfold a shell over up to four ground brood
  from their wave and approach. The escorts match the bastion's pace and are safe from frontal
  blasts. Undermaws lead up to three light brood through a tunnel, and mortarbacks coat the
  barriers they hit so melee brood deal more damage to them.
- **Time your airborne attack.** Pike darters bank to evade incoming shots. Cinder lances
  slow watchtower crews with needle volleys. Ash shrouds shed scales to shorten a searchlight
  beam and release three cinder lances over the wall, or scatter them injured if shot down early.
- **Use your two night orders.** Brood hatch automatically. Spend an order to redirect the
  next hatch to another approach, use **Surge** to bring it out early, or use **Rally** to
  speed up the swarm for five seconds. Redirect toward an opening or rally when several
  hatches are already on the field.

Open the **Night Report** next to **Weapons** during the day to review each completed assault.
It shows damage dealt by brood type, damage taken by Outpost weapon, and casualties. Switch
between totals and averages per deployed creature or weapon. The victory screen includes the
final night and earlier reports.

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
| `Esc` | Exit placement, close a panel, or toggle the in-game menu. |
| `Enter` | Start a solo night or toggle LAN readiness. |
| `E` | Open **Enemies** as the Outpost or **Weapons** as the Hive. Both pause solo combat and close with `E`, `S`, or `Esc`. |
| `B` | Hide or show the Outpost's weapon and resupply panel at night. |
| `R` | Open or close the Night Report during the day or after a Hive victory. |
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
| **Battle** | Open the night defense and resupply controls, including pause and speed in solo play. |
| **Finish** | Exit placement mode. |
