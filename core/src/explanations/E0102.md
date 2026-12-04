The program uses the `fby` operator, and the feature `fby` of the `kind2`
dialect is off.

```lustre
node count(tick: bool) returns (n: int);
let
  n = 0 fby (if tick then n + 1 else n);
tel
```

`a fby b` ("followed by") is `a` in the first step and the previous value of
`b` afterwards. It means the same as `a -> pre b`:

```lustre
  n = 0 -> pre (if tick then n + 1 else n);
```

Kind 2 3.0.0 has no `fby` operator, so the `kind2` dialect leaves it off by
default. The development version of Kind 2 adds it, and this toolchain already
follows that version's reading: `fby` binds tighter than the arithmetic
operators, so `0 fby n + 1` means `(0 fby n) + 1`.

To use `fby`, turn the feature on:

```sh
lustre check --feature fby=on file.lus
```
