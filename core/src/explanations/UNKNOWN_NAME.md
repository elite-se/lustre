The program uses a name that no declaration introduces.

```lustre
node n(count: int) returns (y: int);
let
  y = cuont + 1;
tel
```

A variable must be an input, an output or a local variable of the node, or a
constant. A node or function must be declared somewhere in the program; the
order of declarations does not matter. A type must be declared with `type`.

When a declared name is close to the unknown one, the error suggests it.
