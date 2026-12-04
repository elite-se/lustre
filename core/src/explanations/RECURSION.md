A node calls itself, directly or through other nodes.

```lustre
node n(x: int) returns (y: int);
let
  y = n(x) + 1;
tel
```

Every call of a node is a separate copy of it with its own memory. A node that
contains a copy of itself would be infinitely large, so Lustre does not allow
recursion. Use `pre` to refer to an earlier value of a stream.
