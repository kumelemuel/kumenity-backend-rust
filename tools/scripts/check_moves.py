#!/usr/bin/env python3
"""Verifica un commit de movimiento (regla de movimientos, §5.1 de
docs/harness-adoption.md).

Uso: python3 tools/scripts/check_moves.py [<commit>]   (por defecto, HEAD)

Compara <commit> con su padre y exige:

- cada archivo renombrado o movido conserva el contenido (similitud 100 %);
- en los demás `.rs` modificados, cada línea agregada o quitada es parte de
  una sentencia `use` (también en varias líneas) o de una declaración de
  módulo (`mod x;`);
- los demás archivos modificados son manifiestos (`Cargo.toml`) o
  `Cargo.lock`;
- no se agregan ni se borran archivos fuera de los renombres.

Imprime el resumen y sale con 1 si algo no cumple.
"""

import re
import subprocess
import sys

USE_START = re.compile(r"^\s*(pub(\([^)]*\))?\s+)?use\b")
MOD_DECL = re.compile(r"^\s*(pub(\([^)]*\))?\s+)?mod\s+\w+\s*;\s*$")
HUNK = re.compile(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")
MANIFESTS = ("Cargo.toml", "Cargo.lock")


def git(*args):
    return subprocess.run(
        ["git", *args], check=True, capture_output=True, text=True
    ).stdout


def use_lines(text):
    """Números de línea (desde 1) que pertenecen a una sentencia `use` o a una
    declaración de módulo."""
    lines = text.splitlines()
    allowed = set()
    inside = False
    for number, line in enumerate(lines, start=1):
        if not inside and USE_START.match(line):
            inside = True
        if inside:
            allowed.add(number)
            if ";" in line:
                inside = False
        elif MOD_DECL.match(line):
            allowed.add(number)
    return allowed


def changed_lines(parent, commit, path):
    """Líneas quitadas (en el padre) y agregadas (en el commit) de `path`."""
    removed, added = [], []
    diff = git("diff", "-U0", "--no-color", parent, commit, "--", path)
    for line in diff.splitlines():
        match = HUNK.match(line)
        if not match:
            continue
        old_start, old_len, new_start, new_len = match.groups()
        old_len = 1 if old_len is None else int(old_len)
        new_len = 1 if new_len is None else int(new_len)
        removed.extend(range(int(old_start), int(old_start) + old_len))
        added.extend(range(int(new_start), int(new_start) + new_len))
    return removed, added


def main():
    commit = sys.argv[1] if len(sys.argv) > 1 else "HEAD"
    parent = f"{commit}^"
    status = git("diff", "-M", "--name-status", parent, commit)
    problems = []
    renames, uses, manifests = [], [], []

    for entry in status.splitlines():
        fields = entry.split("\t")
        kind = fields[0]
        if kind.startswith("R"):
            similarity = int(kind[1:])
            source, target = fields[1], fields[2]
            renames.append(f"{source} -> {target} ({similarity} %)")
            if similarity != 100:
                problems.append(f"{target}: movido con cambios ({similarity} %)")
            continue
        path = fields[1]
        if kind != "M":
            problems.append(f"{path}: {kind} fuera de un renombre")
            continue
        if path.endswith(MANIFESTS):
            manifests.append(path)
            continue
        if not path.endswith(".rs"):
            problems.append(f"{path}: modificado y no es .rs ni un manifiesto")
            continue
        removed, added = changed_lines(parent, commit, path)
        old_ok = use_lines(git("show", f"{parent}:{path}"))
        new_ok = use_lines(git("show", f"{commit}:{path}"))
        bad = [f"-{n}" for n in removed if n not in old_ok]
        bad += [f"+{n}" for n in added if n not in new_ok]
        if bad:
            problems.append(f"{path}: líneas fuera de un `use` ({', '.join(bad)})")
        else:
            uses.append(f"{path} (-{len(removed)} +{len(added)})")

    print(f"Commit {git('rev-parse', '--short', commit).strip()}")
    print(f"\nRenombres ({len(renames)}):")
    print("\n".join(f"  {r}" for r in renames) or "  ninguno")
    print(f"\n.rs con solo cambios en `use` o `mod` ({len(uses)}):")
    print("\n".join(f"  {u}" for u in uses) or "  ninguno")
    print(f"\nManifiestos ({len(manifests)}):")
    print("\n".join(f"  {m}" for m in manifests) or "  ninguno")
    if problems:
        print(f"\nNo cumple ({len(problems)}):")
        print("\n".join(f"  {p}" for p in problems))
        return 1
    print("\nOK: el commit solo mueve archivos y ajusta rutas.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
