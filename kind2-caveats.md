# Kind 2 caveats

Behaviour of Kind 2 3.0.0 that looks wrong or odd, found while the `kind2` dialect was
made to match it. Each entry has a program that shows it, what Kind 2 says, why it
looks wrong, and what this toolchain does. They are here to be checked again and
reported to the Kind 2 project; none is reported yet.

The `kind2` dialect copies Kind 2's behaviour where it can. Where the behaviour is a
choice, a feature flag switches it, and the flag's default is Kind 2's (PLAN.md,
section 4.1). Where Kind 2 crashes, there is no behaviour to copy: the dialect gives
the program its plain meaning.

All entries were seen with `kind2 v3.0.0` and its default options.

## Likely bugs

### 1. A violated subrange of an output goes unreported

```lustre
node n(x: int) returns (y: subrange [0, 3] of int);
let
  y = 5;
tel
```

Kind 2 reports no property. With `-json`, it lists `SubRange[L1C25]` only as a
generated candidate, falsifiable.

Kind 2 narrows the type of each variable by an interval analysis of its equation
(`lustreAbstractInterpretation.ml`): here `y` becomes `[5, 3]`. The normalizer then
emits two constraints for `y` (`mk_enum_range_expr` in `lustreAstNormalizer.ml`): the
narrowed range as a candidate, and the declared range `0 <= y <= 3` as a real
guarantee. Both get the name `SubRange[L1C25]`, and the candidate replaces the
guarantee. The same happens for `y = 2`, `y = 1 + 4`, `if c then 1 else 5`, and
`y = x` with `x: subrange [0, 2] of int`: whenever the analysis narrows an output of
the node analysed. For a local variable, the real check survives the clash; a called
node's checks are all real.

This toolchain: feature `subrange-candidates`, on by default, leaves the same checks
out (`core/src/intervals.rs` repeats the analysis). Off, every subrange is checked,
and `y = 5` is falsified.

### 2. The interval analysis subtracts bound from bound, and the result crashes

```lustre
node n(x: subrange [0, 2] of int) returns (y: subrange [0, 3] of int);
let
  y = 3 - x;
tel
```

Kind 2 fails:

```text
Runtime failure in property directed reachability (QE): Falsified property 'SubRange[L1C44]' (l=1) was proven 1-true too!
Runtime failure in inductive step: Property 'SubRange[L1C44]' proven invariant was falsified too!
```

`interpret_int_binary_expr` applies `+`, `-` and `*` to the lower bounds and to the
upper bounds separately. For `3 - x` that gives `[3 - 0, 3 - 2] = [3, 1]`, an empty
range, where `[1, 3]` is right. `*` has the same flaw with negative bounds. The empty
candidate then makes the engines contradict each other.

This toolchain repeats the analysis as it is, so that entry 1 matches; `y` is then
not checked, and nothing is reported, as in Kind 2.

### 3. `/` on two machine integer constants crashes

```lustre
node n(x: int8) returns (y: int8);
let
  y = (int8 7) / (int8 2);
  check y = (int8 3);
tel
```

Kind 2 fails while reading the program:

```text
Error opening input file '...': File "src/lustre/lustreExpr.ml", line 2352, characters 6-12: Assertion failed
```

With a variable on either side, `/` on machine integers works and means `div`:
`a / b = a div b` is valid for `int8` and `uint8`.

This toolchain: `/` on machine integers is `div`, also between constants.

### 4. The inductive step fails on a falsifiable property over machine integers

```lustre
node n(a, b: uint8) returns (y: uint8);
let
  y = a;
  check y = b;
tel
```

Kind 2 reports the property falsified, and fails:

```text
Runtime failure in inductive step: SMT solver failed: "line 63 column 57: Sorts (_ BitVec 64) and (_ BitVec 2) are incompatible"
```

Kind 2's inductive step builds an ill-sorted SMT term whenever a property over
machine integers narrower than 64 bits is falsifiable: the same for `int8`,
`uint16` and `int32`, with any operators, but not for `uint64`, and not for a
valid property. Whether a run shows the failure depends on timing: Kind 2 runs its
engines in parallel, and when bounded model checking or IC3 falsifies the property
first, the run ends with the property falsified and no error. The verdicts are
right either way.

It first showed up with a division by a variable that may be zero, `(int8 5) div x`
with `check x = (int8 0) => y = (int8 0)`. With a constant zero divisor,
`a div (int8 0)`, Kind 2 reports `Caught exception in invariant generator:
Division_by_zero` and goes on.

This toolchain has no such failure. It gives a division by zero the value that
SMT-LIB gives it (`bvsdiv` and `bvudiv`: all ones for `bvudiv`, `-1` or `1` for
`bvsdiv`), in the prover and the interpreter alike; the division above is falsified
with `x = 0`, `y = -1`.

### 5. The interpreter loses the sign of `-0.5`

Given the input `-0.5` for a `real`, Kind 2's interpreter reads `1/2`. A negative
decimal with a zero before the point loses its sign; `-1.5` is read correctly.

This toolchain reads `-0.5`. Traces compared with Kind 2 avoid such inputs.

### 6. The interval analysis ignores the default of an activated node

```lustre
node f() returns (z: subrange [0, 3] of int);
let
  z = 1;
tel

node n(c: bool) returns (y: subrange [0, 5] of int);
let
  y = (activate f every c initial default 9)();
tel
```

Kind 2 reports no property for `y`, although `y` is 9 until `c` first holds. The
interval analysis narrows `y` to the declared range of `f`'s output, `[0, 3]`, as for a
plain call, without the default; as in entry 1, the narrowed range becomes a
candidate and replaces the check of `y`'s declared range. The same holds for
`condact(c, f(), 9)`. With `initial default 4`, inside `y`'s range but outside
`[0, 3]`, Kind 2 fails:

```text
Runtime failure in property directed reachability (QE): Falsified property 'SubRange[L2C26]' (l=1) was proven 1-true too!
```

This toolchain repeats the analysis as it is, with feature `subrange-candidates`.

### 7. An absolute path in `include` is never found

```lustre
include "/home/me/lib.lus"
```

Kind 2 fails, though the file exists:

```text
Parser error at main.lus:1:27: Include file '/home/me/lib.lus' was not found in search path
```

Kind 2 looks for an included file in the directory of the file that includes it, then
in each `--include_dir`, and joins the path to each directory, an absolute one too.
The joined path names no file, wherever the including file is. Only `--include_dir /`
makes the path work: `/` joined to it names the file.

This toolchain reads the file that the absolute path names.

### 8. Integer literals of 62 bits and more are misread or crash

```lustre
node n(x: int) returns (y: int);
let
  y = x;
  check 0x4000000000000000 > 0;
tel
```

Kind 2 falsifies the property: it reads `0x4000000000000000`, which is 2^62, as -2^62.
Kind 2 reads integer literals into OCaml's 63-bit integers (`int_of_string`). A
hexadecimal literal from 2^62 to 2^63 - 1 wraps around to a negative number:
`0x7FFFFFFFFFFFFFFF = -1` is valid. A larger one, and a decimal literal from 2^62
(`4611686018427387904`), fail:

```text
Error opening input file 'n.lus': Failure("int_of_string")
```

`int` is unbounded everywhere else in Kind 2, so the literal's value is lost only on
the way in.

This toolchain reads every literal exactly: the property is valid. Hexadecimal reals
(`0x1.8p-1`) are exact in Kind 2 too, and here.

### 9. An `if` block that defines an array whole in one branch crashes

```lustre
node n(c: bool; x: int) returns (a: int^3);
let
  if c then a[i] = i + x; else a = [7, 8, 9]; fi
tel
```

Kind 2 fails:

```text
Error opening input file 'n.lus': File "src/lustre/lustreAbstractInterpretation.ml", line 474, characters 11-17: Assertion failed
```

One branch defines `a` element by element, the other whole. With both branches
element by element (`a[i] = ...` and `a[j] = ...`, even with other index names) or
both whole, Kind 2 reads the block.

This toolchain gives it its plain meaning: `a[i] = if c then i + x else [7, 8, 9][i]`.

## Questionable behaviour

### 10. Slicing drops the assertions of a call that nothing checked reads

```lustre
node f(a: int) returns (b: int);
let
  b = a;
  assert a > 0;
tel

node n(x: int) returns (z: int);
var w: int;
let
  w = f(x);
  z = x;
  check z > 0;
tel
```

Kind 2 falsifies `z > 0`. Nothing checked reads `w`, so slicing (`--slice_nodes`, on
by default) leaves out the call of `f`, and with it the assertion `a > 0`, which would
make the property valid. Kind 2 also warns `Assertions are not checked; please
consider using a contract assumption instead`.

An assertion constrains the inputs whether or not its node's outputs are read. That
slicing changes a verdict looks unintended.

This toolchain: feature `slicing`, on by default, does the same. Off, every call
counts, and `z > 0` is valid.

### 11. Slicing keeps some calls and not others for no clear reason

Slicing leaves out a call that nothing checked reads, with its properties and contract
checks. A call of a node whose output has a subrange with constant bounds is kept, and
its other properties are checked too:

```lustre
node f(a: int) returns (b: subrange [0, 3] of int);
let
  b = a;
  check b = a + 1;
tel

node n(x: int) returns (z: int);
var w: int;
let
  w = f(x);
  z = x;
  check true;
tel
```

Kind 2 reports `f[...].SubRange[...]` and `f[...].InvProp[...]`, both falsifiable. With
the bound `subrange [0, k] of int`, `k` an input of `f`, or with a contract guarantee
on `b` instead of the subrange, the call is left out and nothing of `f` is reported.

This toolchain: feature `slicing` keeps the same calls.

### 12. A record type may declare a field twice

```lustre
type reading = struct { value: int; value: bool };
```

Kind 2 accepts the type without a word. `r.value` reads the first declaration, and a
record value must give `value` something that fits both: `reading { value = 1 }` is a
type error ("expect bool"), and so is `reading { value = true }` ("expect int"). No
value of the type can be written.

This toolchain: feature `duplicate-fields`, on by default, accepts the type with
warning W0204. Off, it is error E0203.

### 13. A ghost variable may have the name of an input or an output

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

Kind 2 accepts the ghost and reads the input wherever `x` stands: the guarantee is
falsifiable, and the ghost is never read.

This toolchain does the same, with warning W0203.

### 14. A function's subrange bound may have state

```lustre
function f(k: int; x: subrange [0, pre k] of int) returns (y: int);
let
  y = x;
tel
```

A function has no `pre`, `->` or `fby` anywhere else; Kind 2 rejects them in a
function's body and contract (`Illegal arrow in expression, function contracts cannot
have state`). In a bound it accepts them, with only the warning `Unguarded pre in
expression (pre k)`, and the bound then has memory, as in a node.

This toolchain: feature `state-in-function-bounds`, on by default, does the same. Off,
it is error E0210.

### 15. `--@contract` is a comment, without a word

```lustre
node n(x: int) returns (y: int);
--@contract guarantee y > x;
let
  y = x;
tel
```

Kind 2 reads `(*@contract ... *)` and `/*@contract ... */` as contracts, and
`--@contract` as a comment. The guarantee, which is false, goes unchecked, and Kind 2
says nothing.

This toolchain does the same, with warning W0006.

### 16. A subrange bound may read the variable itself

```lustre
node n(k: int) returns (y: subrange [0, y] of int);
let
  y = k;
tel
```

Kind 2 accepts it and checks `(0 <= y) and (y <= y)`. The upper bound says nothing.

This toolchain does the same.

### 17. The text of a narrowed subrange check shows the narrowed bounds

For `returns (y, w: subrange [0, 3] of int)` with `w = 0`, Kind 2 prints the check of
`w` as `(0 <= w) and (w <= 0)`; for `y = if c then 1 else 5` with `y` in `[0, 3]`, as
`(1 <= y) and (y <= 3)`. The declared range does not appear. This is entry 1 seen from
the output.

## Limitations of the interpreter

### 18. No inputs of machine integer or array types

Kind 2's interpreter (`--enable interpreter`) reads no machine integer inputs and no
array inputs. Traces compared with it take such values from `int` inputs converted in
the program.

### 19. Records are read and printed by field

The interpreter reads a record input as one column per field (`a.x`, `a.y`), and
prints a record output as one stream per field. That is a format, not a fault; the
comparison script converts.
