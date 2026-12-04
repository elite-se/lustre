An output or a local variable has no equation.

```lustre
node n(x: int) returns (y, z: int);
let
  y = x;
tel
```

Every output and every local variable needs exactly one equation, because its
value must be known in every step. Add an equation for `z`, or remove the
declaration.
