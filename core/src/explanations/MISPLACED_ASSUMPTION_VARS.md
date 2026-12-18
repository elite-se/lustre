A contract declaration names variables in `assumption_vars`.

```lustre
contract spec(x: int) returns (y: int);
let
  assumption_vars x;
  guarantee y > 0;
tel
```

`assumption_vars` names the inputs and outputs of a node that Kind 2's
assumption generation may read, when that is switched on. Kind 2 accepts it
only in the contract of a node, written in the node itself, and rejects it in
a contract declaration, which many nodes can import. It changes no verdict.

Move it into the contract of the node that imports the contract:

```lustre
node main(x: int) returns (y: int);
(*@contract
  import spec(x) returns (y);
  assumption_vars x;
*)
let
  y = x;
tel
```
