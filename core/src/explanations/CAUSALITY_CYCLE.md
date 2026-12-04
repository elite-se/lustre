A variable depends on its own value within the same step.

```lustre
node n(a: int) returns (x, y: int);
let
  x = y + a;
  y = x;
tel
```

To compute `x` in a step, the program needs `y` in that step, and for `y` it
needs `x`. No order of evaluation exists.

Break the cycle with `pre`, which reads the value of the previous step, and
give the first step a value with `->`:

```lustre
  x = a -> pre y + a;
  y = x;
```

A dependency through a node call counts only where the called node really
passes an input through to an output within one step.
