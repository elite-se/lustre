A call passes a different number of arguments than the node declares inputs.

```lustre
node add(a, b: int) returns (s: int);
let
  s = a + b;
tel

node n(x: int) returns (y: int);
let
  y = add(x);
tel
```

`add` has two inputs. Pass one argument for each input, in the order of the
declaration.
