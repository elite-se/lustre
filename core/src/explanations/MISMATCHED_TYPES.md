A value has one type where the program requires another.

```lustre
node n(x: int) returns (v: real);
let
  v = 0 -> pre v + 1.5;
tel
```

`v` is `real`, and `0` is an `int`. Lustre never converts between `int` and
`real` on its own, so every operand must already have the right type. Write
the literal as `0.0`, or convert a value with `real x` or `int x`.

The same rule covers operators. `+`, `-`, `*` and `/` take two `int` or two
`real` operands, `div` and `mod` take two `int`, the comparisons take two
numbers of the same type, and `and`, `or`, `xor`, `=>` and `not` take `bool`.
Both branches of an `if` and both sides of `->` must have the same type.
