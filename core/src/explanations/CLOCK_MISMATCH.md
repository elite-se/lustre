A value is used on a clock where it does not belong.

```lustre
node n(c, d: bool; x: int) returns (y: int);
let
  y = merge(c; x when d; 0 when not c);
tel
```

As in Kind 2, clocks appear in two places:

- `merge(c; a; b)` is `a` where `c` holds and `b` elsewhere. A case may sample
  its value on the case's own clock: `x when c` in the case for `true`,
  `x when not c` in the case for `false`, `x when A(c)` in the case for `A` of
  `merge c (A -> ...) (B -> ...)`. `when` is allowed only as the whole of a
  case, or of an argument of an activated node in a case.
- `(activate f every c initial default d)(x)` runs `f` only where `c` holds.
  Without `initial default`, its outputs have no value before its first step;
  Kind 2 allows that only as the whole of a case of `merge`, whose clock is the
  activation's: `merge(c; (activate f every c)(x); 0 when not c)`.

The cases of `merge` on a `bool` come in the order `true`, `false`; the cases
on an enumeration name each of its values once.
