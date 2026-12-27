# Contributing

Sevyn Open Replacements exists to replace licensed game tech with open
source that is measurably better. Contributions are welcome under the rules
below — they are the program, not bureaucracy.

## The build rules

1. **Build it properly.** No shims, no stubs, no approximation labeled as
   the real technique. If a system can't be done properly yet, say so
   plainly and land the honest partial with its limits documented — never
   fake success.
2. **"Better" must be measurable.** Every replacement names the axis where
   it beats the licensed original (coverage, cost, determinism,
   inspectability, per-game tuning, speed). That axis appears in the proof
   criteria with numbers: benchmarks, frame-time graphs, file-size curves,
   determinism hashes. The trailing axis is stated just as plainly, with
   what closes it.
3. **Original assets only.** No copied licensed code, assets, models,
   weights, or text. Adopting a genuinely open library (MIT / Apache / BSD /
   zlib / CC0) is encouraged and satisfies the principle; record its license
   in the directory that adopts it. Source-available-but-restricted
   licenses do not satisfy the principle.
4. **No binary blobs, no patent-pool codecs as load-bearing paths, no
   hosted-service dependencies that can be revoked, no kernel anti-cheat.**
5. **License scanner gate.** Every dependency and asset carries provenance
   (source + license) in the cook/bundle manifest. The
   [license scanner](license-scanner/) fails the build on a non-open asset
   or dependency. If the scanner flags your change, the change is wrong,
   not the scanner.
6. **Adaptive by default.** Systems expose quality knobs and tier budgets
   to the engine's adaptive runtime and report their frame cost. A system
   without knobs is unfinished.
7. **Proof over claims.** A replacement is done when its proof (benchmark,
   demo game, published graph) demonstrates it — not when code merges.
   Label states precisely: planned ≠ building ≠ merged ≠ proven.

## Developer Certificate of Origin (DCO)

We use the [Developer Certificate of Origin](https://developercertificate.org/)
instead of a CLA. By signing off your commits you certify you wrote the
contribution or have the right to submit it under the project's license
(GPL-3.0-or-later).

Sign off every commit:

```
git commit -s -m "your message"
```

which appends:

```
Signed-off-by: Your Name <your@email>
```

No copyright assignment is required or requested. Your contribution stays
yours, licensed to everyone under GPL-3.0-or-later — the same terms as the
project. That is the point: no lock-in applies to contributors too.
