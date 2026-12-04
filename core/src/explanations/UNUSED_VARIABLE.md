A local variable is declared and defined, and nothing reads it.

```lustre
node n(x: int) returns (y: int);
var doubled: int;
let
  doubled = 2 * x;
  y = x;
tel
```

The variable has no effect on the outputs or the properties of the node. It is
often the trace of a mistake: here `y` was probably meant to be `doubled`.
Remove the variable, or use it.
