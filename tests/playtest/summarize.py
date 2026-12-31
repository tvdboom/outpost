"""Summarize the headless playtest CSVs with the Python standard library."""

import argparse
import csv
from collections import Counter, defaultdict
from pathlib import Path
from statistics import median


def read(directory, filename):
    with (directory / filename).open(encoding="utf-8", newline="") as stream:
        yield from csv.DictReader(stream)


def by_strategy(rows):
    groups = defaultdict(list)
    for row in rows:
        groups[row["strategy"]].append(row)
    return groups


def percent(part, whole):
    return f"{100 * part / whole:.1f}%" if whole else "—"


def print_hive(directory, checkpoints, curve_only):
    rows = list(read(directory, "games.csv"))
    print(f"{'Strategy':<14}{'Starts':>8}" + "".join(
        f"By N{number}".rjust(8) for number in checkpoints
    ) + f"{'Capped':>8}{'Timeout':>8}{'Med win':>8}")
    for strategy, games in [*by_strategy(rows).items(), ("all", rows)]:
        wins = [int(game["last_night"]) for game in games if game["outcome"] == "won"]
        counts = Counter(game["outcome"] for game in games)
        print(f"{strategy:<14}{len(games):>8}" + "".join(
            percent(sum(night <= number for night in wins), len(games)).rjust(8)
            for number in checkpoints
        ) + f"{counts['capped']:>8}{counts['timeout']:>8}"
            + (f"{median(wins):>8g}" if wins else "—".rjust(8)))

    if not curve_only:
        for strategy, nights in by_strategy(read(directory, "nights.csv")).items():
            print(f"\n{strategy} | night outcomes (medians per assault)")
            print("  Night  Reached     Won  Breached   Brood  Army cost  Workers  Orders  Casts")
            by_night = defaultdict(list)
            for row in nights:
                by_night[int(row["night"])].append(row)
            for number, attempts in sorted(by_night.items()):
                reached = len(attempts)
                wins = sum(row["outcome"] == "won" for row in attempts)
                breaches = sum(int(row["breaches"]) > 0 for row in attempts)
                medians = [median(int(row[key]) for row in attempts) for key in
                           ("brood", "army_capacity", "workers", "night_orders", "culture_casts")]
                print(f"  {number:>5}  {reached:>7}  {wins:>6}  {percent(breaches, reached):>8}"
                      f"  {medians[0]:>6g}  {medians[1]:>9g}  {medians[2]:>7g}"
                      f"  {medians[3]:>6g}  {medians[4]:>5g}")


def print_curve(directory, checkpoints):
    rows = list(read(directory, "games.csv"))
    print("Strategy".ljust(14) + "".join(f"N{number:>2}".rjust(8) for number in checkpoints))
    for strategy, games in [*by_strategy(rows).items(), ("all", rows)]:
        cleared = Counter(int(game["nights_cleared"]) for game in games)
        print(strategy.ljust(14) + "".join(
            percent(sum(count for night, count in cleared.items() if night >= number), len(games)).rjust(8)
            for number in checkpoints
        ))
    if rows:
        losses = Counter(int(game["last_night"]) for game in rows if game["outcome"] != "cleared")
        print("Drop (pp)".ljust(14) + "".join(
            f"{100 * losses[number] / len(rows):8.1f}" for number in checkpoints
        ))


def print_summary(directory, checkpoints):
    games = by_strategy(read(directory, "games.csv"))
    nights = by_strategy(read(directory, "nights.csv"))
    enemies = by_strategy(read(directory, "enemies.csv"))
    weapons = by_strategy(read(directory, "weapons.csv"))
    research = by_strategy(read(directory, "research.csv"))
    for strategy, campaigns in games.items():
        counts = len(campaigns)
        cleared = [int(game["nights_cleared"]) for game in campaigns]
        terminals = Counter(game["outcome"] for game in campaigns)
        used = nights[strategy]
        print(f"\n{strategy} | {counts} games, median {median(cleared):g} cleared"
              f" | {terminals['cleared']} capped, {terminals['defeated']} defeated,"
              f" {terminals['timeout']} timed out")
        print("  Survival " + "  ".join(
            f"N{number} {percent(sum(n >= number for n in cleared), counts)}"
            for number in checkpoints
        ))
        print("  Night  Reached  Cleared  Low ammo  Breached  Casualties/game")
        by_night = defaultdict(list)
        for row in used:
            by_night[int(row["night"])].append(row)
        for number, rows in sorted(by_night.items()):
            reached = len(rows)
            won = sum(row["outcome"] == "cleared" for row in rows)
            low = sum(bool(row["first_ammo_below_12"]) for row in rows)
            breached = sum(int(row["breaches"]) > 0 for row in rows)
            losses = sum(int(row["casualties"]) for row in rows)
            print(f"  {number:>5}  {reached:>7}  {percent(won, reached):>7}"
                  f"  {percent(low, reached):>8}  {percent(breached, reached):>8}"
                  f"  {losses / reached:>15.2f}")

        casualties = Counter()
        for row in enemies[strategy]:
            casualties[row["kind"]] += int(row["soldiers_killed"])
        if sum(casualties.values()):
            print("  Most credited soldier kills " + ", ".join(
                f"{kind} {percent(total, sum(casualties.values()))}"
                for kind, total in casualties.most_common(5) if total
            ))
        damage = Counter()
        for row in weapons[strategy]:
            damage[row["weapon"]] += float(row["damage"])
        if sum(damage.values()):
            print("  Largest damage shares " + ", ".join(
                f"{weapon} {percent(total, sum(damage.values()))}"
                for weapon, total in damage.most_common(6) if total
            ))
        projects = defaultdict(list)
        for row in research[strategy]:
            projects[row["project"]].append(int(row["first_night"]))
        if projects:
            print("  Research reached (campaign share, median first night among those that reached)")
            for project, completed in sorted(projects.items(), key=lambda item: median(item[1])):
                print(f"    {project} {percent(len(completed), counts)} N{median(completed):g}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", nargs="?", type=Path, default=Path("target/playtest"))
    parser.add_argument("--checkpoints", nargs="+", type=int, default=[1, 2, 3, 5, 8, 12, 20])
    parser.add_argument("--curve", action="store_true", help="show cumulative rates in one table")
    args = parser.parse_args()
    first = next(read(args.directory, "games.csv"), None)
    if first and "nights_cleared" not in first:
        print_hive(args.directory, args.checkpoints, args.curve)
    elif args.curve:
        print_curve(args.directory, args.checkpoints)
    else:
        print_summary(args.directory, args.checkpoints)
