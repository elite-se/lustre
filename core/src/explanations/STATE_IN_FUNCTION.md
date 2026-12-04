A function uses `pre`, `->` or `fby`, or calls a node.

```lustre
function previous(x: int) returns (y: int);
let
  y = 0 -> pre x;
tel
```

A `function` has no memory: its outputs depend only on its inputs in the same
step. `pre`, `->` and `fby` need memory, and so can any node that the function
calls. Declare `previous` as a `node`, or remove the stateful part.

A function may call other functions.
