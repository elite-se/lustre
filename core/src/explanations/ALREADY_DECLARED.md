Two declarations introduce the same name.

```lustre
node n(x: int) returns (y: int);
var x: int;
let
  x = 1;
  y = x;
tel
```

Inside a node, the inputs, outputs, local variables and constants share one
set of names, and a local name must not hide a global constant either. Rename
one of the two.

Nodes and functions also share one set of names, as do types.
