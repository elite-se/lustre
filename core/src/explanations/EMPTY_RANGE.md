A subrange has a lower bound that is greater than its upper bound.

```lustre
node n(x: subrange [5, 2] of int) returns (y: int);
let
  y = x;
tel
```

No `int` lies between 5 and 2, so no value fits the type. An input of such a
type would make every run impossible, and every property true. Kind 2 rejects
the program as well.

Write the lower bound first:

```lustre
node n(x: subrange [2, 5] of int) returns (y: int);
```
