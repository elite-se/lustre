Two equations define the same variable.

```lustre
node n(x: int) returns (y: int);
let
  y = x;
  y = x + 1;
tel
```

An equation in Lustre is a definition, not an assignment: `y` is the stream on
the right-hand side, in every step. A second equation would contradict the
first. To choose between two values, write one equation with `if`:

```lustre
  y = if x > 0 then x else x + 1;
```
