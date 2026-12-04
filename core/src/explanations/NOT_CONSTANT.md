The value of a constant depends on a variable.

```lustre
node n(x: int) returns (y: int);
const twice: int = 2 * x;
let
  y = twice;
tel
```

A constant has one value for the whole run, and `x` changes from step to step.
The value of a constant may use literals, operators and other constants. Make
`twice` a local variable with an equation instead:

```lustre
var twice: int;
let
  twice = 2 * x;
```
