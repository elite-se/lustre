An equation defines an input or a constant.

```lustre
node n(x: int) returns (y: int);
let
  x = 1;
  y = x;
tel
```

The caller of the node provides the inputs, and a constant gets its value
where it is declared. Only outputs and local variables stand on the left-hand
side of an equation. If the node needs a changed copy of an input, declare a
local variable for it.
