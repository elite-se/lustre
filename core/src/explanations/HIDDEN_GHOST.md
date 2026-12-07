A ghost variable of a contract has the name of an input or an output of the
node.

```lustre
node n(x: int) returns (y: int);
(*@contract
  var x: int = 1;
  guarantee x = 1;
*)
let
  y = x;
tel
```

Kind 2 accepts the ghost, and then reads the input or output wherever the name
stands, in the contract as well. The ghost is never read: the guarantee above
is about the input `x`, and it is false. This toolchain does the same, and
warns.

Give the ghost a name of its own:

```lustre
  var one: int = 1;
  guarantee one = 1;
```
