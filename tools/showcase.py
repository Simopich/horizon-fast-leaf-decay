#!/usr/bin/env python3
"""Verify the packaged mod and leave a repeatable demonstration at spawn."""

import argparse
from pathlib import Path
import subprocess
import time
import tomllib


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server_dir", type=Path)
    parser.add_argument("--launcher", default="horizon-server")
    args = parser.parse_args()
    settings = tomllib.loads((args.server_dir / "server.toml").read_text())
    if (
        settings["world"]["name"] != "fast_leaf_decay_showcase"
        or settings["server"]["port"] != 25611
        or settings["server"]["bind"] != "127.0.0.1"
    ):
        parser.error("Use a dedicated fast_leaf_decay_showcase world on 127.0.0.1:25611.")

    def command(*words):
        return subprocess.check_output(
            [args.launcher, "--dir", str(args.server_dir), "cmd", *words],
            text=True,
            timeout=30,
        ).strip()

    def check(label, *condition):
        result = command("execute", *condition)
        if "Test passed" not in result:
            raise RuntimeError(f"{label} failed. Server reply: {result}")
        print(f"PASS {label}", flush=True)

    def setblock(x, y, z, block):
        command("setblock", str(x), str(y), str(z), block)

    def rows():
        for z in (8, 12):
            setblock(4, 66, z, "minecraft:oak_log")
            for distance in range(1, 7):
                setblock(
                    4 + distance, 66, z,
                    f"minecraft:oak_leaves[distance={distance},persistent=false]",
                )
        setblock(11, 66, 12, "minecraft:birch_log")
        setblock(10, 66, 10, "minecraft:oak_leaves[distance=7,persistent=true]")

    command("forceload", "add", "-16", "-16", "47", "31")
    command("fill", "-2", "65", "4", "28", "65", "21", "minecraft:stone")
    command("fill", "4", "66", "8", "27", "66", "19", "minecraft:air")
    command("gamerule", "minecraft:random_tick_speed", "1")
    rows()
    time.sleep(0.6)
    check("six-step natural leaf has support", "if", "block", "10", "66", "8",
          "minecraft:oak_leaves[distance=6,persistent=false]")

    setblock(4, 66, 8, "minecraft:air")
    setblock(4, 66, 12, "minecraft:air")
    time.sleep(1.3)
    for x in range(5, 11):
        check(f"unsupported leaf at x={x} decayed", "if", "block", str(x), "66", "8",
              "minecraft:air")
        check(f"leaf at x={x} retained alternate support", "if", "block", str(x), "66", "12",
              f"minecraft:oak_leaves[distance={11 - x},persistent=false]")
    check("persistent leaf survived", "if", "block", "10", "66", "10",
          "minecraft:oak_leaves[persistent=true]")

    command("gamerule", "minecraft:random_tick_speed", "0")
    setblock(7, 66, 16, "minecraft:oak_log")
    setblock(8, 66, 16, "minecraft:oak_leaves[distance=1,persistent=false]")
    setblock(7, 66, 16, "minecraft:air")
    time.sleep(1.3)
    check("random tick speed zero keeps unsupported leaves", "if", "block", "8", "66", "16",
          "minecraft:oak_leaves[distance=7,persistent=false]")
    setblock(8, 66, 16, "minecraft:air")
    command("gamerule", "minecraft:random_tick_speed", "1")

    drops = "@e[type=minecraft:item,x=15,y=65,z=7,dx=14,dy=3,dz=14]"
    command("kill", drops)
    for enabled in (False, True):
        command("gamerule", "minecraft:block_drops", str(enabled).lower())
        command("fill", "16", "66", "8", "27", "66", "19",
                "minecraft:oak_leaves[distance=7,persistent=false]")
        time.sleep(2)
        check(f"144 unsupported leaves decayed with block_drops={enabled}", "if", "blocks",
              "16", "66", "8", "27", "66", "19", "16", "72", "8", "all")
        if enabled:
            check("vanilla item drops spawned", "if", "entity", drops)
        else:
            check("block_drops=false suppressed item drops", "unless", "entity", drops)

    rows()
    command("gamerule", "minecraft:respawn_radius", "0")
    command("setworldspawn", "0", "66", "6")
    setblock(2, 66, 6, "minecraft:chest")
    command("item", "replace", "block", "2", "66", "6", "container.0",
            "with", "minecraft:iron_axe")
    command("item", "replace", "block", "2", "66", "6", "container.1",
            "with", "minecraft:oak_sapling", "16")
    command("item", "replace", "block", "2", "66", "6", "container.2",
            "with", "minecraft:oak_leaves", "16")
    command("item", "replace", "block", "2", "66", "6", "container.3",
            "with", "minecraft:oak_log", "16")
    command("gamerule", "minecraft:random_tick_speed", "3")
    command("save-all", "flush")
    print("Showcase ready at (0, 66, 6). Break the west log in each row to compare.")


if __name__ == "__main__":
    main()
