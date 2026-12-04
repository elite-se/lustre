A type declaration gives an enumeration type a second name.

```lustre
type color = enum { red, green };
type light = color;
```

Kind 2 3.0.0 rejects this program: it reads the alias as a second declaration
of the values `red` and `green`. The `kind2` dialect follows Kind 2, so that
every program it accepts also runs in Kind 2.

Use the name of the enumeration itself:

```lustre
type color = enum { red, green };

node lamp(go: bool) returns (light: color);
let
  light = if go then green else red;
tel
```
