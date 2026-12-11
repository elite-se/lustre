A `pre` may be read in the first step, where it has no value.

```lustre
node n(x: int) returns (y: int);
let
  y = pre x;
tel
```

`pre x` is the value of `x` in the step before. The first step has none, so `y`
has no value there: a proof lets it take any value of its type, and a
simulation shows it as `_`. A property that reads it can then fail in the
first step for any reason.

A `pre` on the right of `->` is guarded: `0 -> pre x` is `0` in the first
step. The guard does not reach into the operand of another `pre`, where
`0 -> pre pre x` reads two steps back, nor into the arguments of a call: a
called node reads them from its own first step on, and may remember them. As
in Kind 2, this holds for the arguments of a function too.

To fix the warning, give the first step a value of its own with `->`. Kind 2
warns about the same `pre`s.
