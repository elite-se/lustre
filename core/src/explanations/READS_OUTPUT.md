An assumption of a contract reads an output of the node in the same step.

```lustre
node clamp(x: int) returns (y: int);
(*@contract
  assume y >= 0;
  guarantee y <= 10;
*)
let
  y = if x > 10 then 10 else x;
tel
```

An assumption says what the node expects of its environment: of its inputs,
before it computes its outputs. A caller must make it true, and a caller
cannot choose the node's outputs. Kind 2 rejects such an assumption too, and
so it does an argument of an imported contract that reads an output, and a
ghost variable that does, read by either.

An assumption may read an output of the step before, with `pre`:

```lustre
  assume true -> pre y >= 0;
```

A property of the outputs is a guarantee:

```lustre
  guarantee y >= 0;
```
