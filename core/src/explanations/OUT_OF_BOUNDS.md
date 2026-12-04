An array is read at a constant index outside its size.

```lustre
node last(a: int^3) returns (x: int);
let
  x = a[3];
tel
```

The indices of `int^3` are 0, 1 and 2. Kind 2 lets an element outside the
array have any value, and so does the prover here: a property that depends on
`a[3]` can be falsified by any number. The interpreter gives it no value.

Use an index inside the array:

```lustre
  x = a[2];
```
