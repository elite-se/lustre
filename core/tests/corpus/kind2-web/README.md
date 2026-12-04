# Examples of the Kind 2 web interface

The 40 example programs that the Kind 2 web interface at
<https://kind.cs.uiowa.edu/app/> offers in its menu, copied unchanged on
2026-12-04 from its API (`https://kind.cs.uiowa.edu/kindservices/examples/NAME`).

They are the programs that a new Kind 2 user meets first, so this toolchain
should accept them and compute what Kind 2 computes.

- `STATUS.tsv` records, for each example, whether `lustre check` accepts it, and
  if not, the first thing it reports. A test compares it with the current
  behaviour, so an example that starts or stops working shows up in review.
- `NAME.NODE.trace.csv` records 300 steps of a node of an accepted example, on
  generated inputs. A test replays them. When they were recorded, the outputs
  were compared with Kind 2 3.0.0's interpreter (PLAN.md, section 7.5).

Regenerate both after an intended change, and review the diff:

```sh
BLESS=1 cargo test -p lustre-core --test kind2_web --test traces
```

The examples carry no licence notice. Kind 2 itself is under the Apache 2.0
licence. Check the terms with the Kind 2 authors before this repository is
published.
